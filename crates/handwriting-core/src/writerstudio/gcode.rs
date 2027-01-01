//! Offline deterministic GRBL 1.1 / grblHAL / Grbl_Esp32 / Marlin / Klipper G-code generator
//! supporting Z-axis lift (with optional spring-pen pressure & entry/exit taper),
//! SG90/MG90S servo PWM lift (`M3 S..` / `M5` / `M280 P.. S..` / `SET_SERVO` / `M68 E.. Q..`),
//! custom parking coordinates, dry-run framing, rigid 2-point skewed sheet alignment,
//! bed bounds checks, and duration estimation.
use super::{Project, Stroke, invalid, round_mm};
use crate::{Error, Result};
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
    Hpgl,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "local-fonts", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum GcodeOrigin {
    #[default]
    BottomLeft,
    TopLeft,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "local-fonts", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum GcodeMode {
    #[default]
    Plot,
    Frame,
    FrameThenPause,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "local-fonts", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum MultiPenMode {
    #[default]
    SinglePen,
    PauseOnColor,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "local-fonts", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum GcodeProgress {
    #[default]
    Off,
    Comments,
    M73,
    Lcd,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "local-fonts", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum ServoDialect {
    #[default]
    GrblM3,
    LaserM3M5,
    MarlinM280,
    KlipperSetServo,
    #[serde(rename = "grblhal_m68", alias = "grblhal_m67", alias = "grbl_hal_m67")]
    GrblHalM68,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[cfg_attr(feature = "local-fonts", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct TwoPointAlign {
    pub paper_a: [f64; 2],
    pub paper_b: [f64; 2],
    pub machine_a: [f64; 2],
    pub machine_b: [f64; 2],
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
        #[serde(default)]
        dialect: ServoDialect,
        #[serde(default)]
        servo_pin: u8,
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
fn default_accel() -> f64 {
    500.0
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
    #[serde(default)]
    pub mode: GcodeMode,
    #[serde(default)]
    pub multi_pen: MultiPenMode,
    #[serde(default = "default_draw_feed")]
    pub draw_feed_mm_min: f64,
    #[serde(default)]
    pub travel_feed_mm_min: Option<f64>,
    #[serde(default = "default_accel")]
    pub accel_mm_s2: f64,
    #[serde(default = "default_true")]
    pub corner_slowdown: bool,
    #[serde(default)]
    pub offset_mm: [f64; 2],
    #[serde(default)]
    pub angle_deg: f64,
    #[serde(default)]
    pub two_point_align: Option<TwoPointAlign>,
    #[serde(default)]
    pub bed_mm: Option<[f64; 2]>,
    /// Optional XY parking coordinate in machine millimetres (`-1000..=2000`, default `None` -> `[0, 0]`)
    /// used for end-of-job parking (including `Frame`) and `PauseOnColor` mid-job pen swaps.
    #[serde(default)]
    pub park_mm: Option<[f64; 2]>,
    /// Optional extra dwell in milliseconds (`0..=2000`) after pen-down on short
    /// strokes (`<= 0.45 mm`) so gel/fountain pens leave crisp punctuation dots.
    #[serde(default)]
    pub dot_dwell_ms: u16,
    /// Maximum endpoint gap in millimetres (`0.0..=1.0`, default `0.0` disabled)
    /// below which consecutive same-pen strokes stay pen-down without lifting.
    #[serde(default)]
    pub merge_gap_mm: f64,
    /// Optional 1-based `; Stroke K/N` resume markers and Marlin/Klipper `M73`/`M117`
    /// progress telemetry (default `Off` preserves byte-for-byte output).
    #[serde(default)]
    pub progress: GcodeProgress,
}

impl Default for GcodeConfig {
    fn default() -> Self {
        Self {
            lift: PenLift::default(),
            origin: GcodeOrigin::default(),
            mode: GcodeMode::default(),
            multi_pen: MultiPenMode::default(),
            draw_feed_mm_min: default_draw_feed(),
            travel_feed_mm_min: None,
            accel_mm_s2: default_accel(),
            corner_slowdown: true,
            offset_mm: [0.0, 0.0],
            angle_deg: 0.0,
            two_point_align: None,
            bed_mm: None,
            park_mm: None,
            dot_dwell_ms: 0,
            merge_gap_mm: 0.0,
            progress: GcodeProgress::Off,
        }
    }
}

impl GcodeConfig {
    pub fn validate(&self) -> Result<()> {
        if self.dot_dwell_ms > 2000 {
            return Err(invalid("短点驻留时间 dot_dwell_ms 不能超过 2000 ms"));
        }
        if !self.merge_gap_mm.is_finite() || !(0.0..=1.0).contains(&self.merge_gap_mm) {
            return Err(invalid("微间隙接笔阈值 merge_gap_mm 须在 0 到 1 mm 之间"));
        }
        if self.mode == GcodeMode::Frame && self.progress != GcodeProgress::Off {
            return Err(invalid(
                "空走框定模式 frame 不绘制笔画，不支持开启 progress 进度标记",
            ));
        }
        if !self.draw_feed_mm_min.is_finite() || !(10.0..=30_000.0).contains(&self.draw_feed_mm_min)
        {
            return Err(invalid("落笔进给速度须在 10 到 30000 mm/min 之间"));
        }
        if let Some(travel) = self.travel_feed_mm_min
            && (!travel.is_finite() || !(10.0..=60_000.0).contains(&travel))
        {
            return Err(invalid("空程进给速度须在 10 到 60000 mm/min 之间"));
        }
        if !self.accel_mm_s2.is_finite() || !(10.0..=50_000.0).contains(&self.accel_mm_s2) {
            return Err(invalid("加速度须在 10 到 50000 mm/s^2 之间"));
        }
        validate_rigid_transform(self.offset_mm, self.angle_deg, self.two_point_align)?;
        if let Some([bw, bh]) = self.bed_mm
            && (!bw.is_finite()
                || !bh.is_finite()
                || !(10.0..=2000.0).contains(&bw)
                || !(10.0..=2000.0).contains(&bh))
        {
            return Err(invalid("机床行程 bed_mm 须在 10 到 2000 mm 之间"));
        }
        if let Some([px, py]) = self.park_mm {
            if !px.is_finite()
                || !py.is_finite()
                || !(-1000.0..=2000.0).contains(&px)
                || !(-1000.0..=2000.0).contains(&py)
            {
                return Err(invalid("停靠坐标 park_mm 须在 -1000 到 2000 mm 之间"));
            }
            if let Some([bw, bh]) = self.bed_mm
                && (px < -1e-4 || py < -1e-4 || px > bw + 1e-4 || py > bh + 1e-4)
            {
                return Err(invalid("停靠坐标 park_mm 超出机床行程 bed_mm"));
            }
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
                dialect,
                servo_pin,
            } => {
                let limit = match dialect {
                    ServoDialect::MarlinM280 | ServoDialect::KlipperSetServo => 180,
                    ServoDialect::GrblHalM68 => 100,
                    ServoDialect::GrblM3 | ServoDialect::LaserM3M5 => 1000,
                };
                if pen_up_pwm > limit || pen_down_pwm > limit || pen_up_pwm == pen_down_pwm {
                    return Err(invalid(match dialect {
                        ServoDialect::MarlinM280 => {
                            "Marlin 舵机角度须在 0 到 180 之间且抬笔与落笔值不能相同"
                        }
                        ServoDialect::KlipperSetServo => {
                            "Klipper 舵机角度须在 0 到 180 之间且抬笔与落笔值不能相同"
                        }
                        ServoDialect::GrblHalM68 => {
                            "grblHAL M68 模拟输出值 Q 须在 0 到 100 之间且抬笔与落笔值不能相同"
                        }
                        _ => "舵机 PWM 须在 0 到 1000 之间且抬笔与落笔值不能相同",
                    }));
                }
                if dialect == ServoDialect::MarlinM280 && servo_pin > 15 {
                    return Err(invalid("Marlin 舵机引脚编号 servo_pin 须在 0 到 15 之间"));
                }
                if dialect == ServoDialect::GrblHalM68 && servo_pin > 15 {
                    return Err(invalid(
                        "grblHAL 模拟输出端口号 servo_pin 须在 0 到 15 之间",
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

pub(super) fn validate_rigid_transform(
    offset_mm: [f64; 2],
    angle_deg: f64,
    two_point_align: Option<TwoPointAlign>,
) -> Result<()> {
    if !offset_mm[0].is_finite()
        || !offset_mm[1].is_finite()
        || !(-1000.0..=1000.0).contains(&offset_mm[0])
        || !(-1000.0..=1000.0).contains(&offset_mm[1])
    {
        return Err(invalid("坐标平移偏移须在 -1000 到 1000 mm 之间"));
    }
    if !angle_deg.is_finite() || !(-180.0..=180.0).contains(&angle_deg) {
        return Err(invalid("纸张旋转角度须在 -180 到 180 度之间"));
    }
    if let Some(align) = two_point_align {
        if offset_mm != [0.0, 0.0] || angle_deg != 0.0 {
            return Err(invalid(
                "两点斜纸对齐不能与 offset_mm 或 angle_deg 同时设置",
            ));
        }
        for pt in [
            align.paper_a,
            align.paper_b,
            align.machine_a,
            align.machine_b,
        ] {
            if !pt[0].is_finite()
                || !pt[1].is_finite()
                || !(-10_000.0..=10_000.0).contains(&pt[0])
                || !(-10_000.0..=10_000.0).contains(&pt[1])
            {
                return Err(invalid(
                    "两点对齐坐标须为 -10000 到 10000 mm 之间的有限数值",
                ));
            }
        }
        let dp = (align.paper_b[0] - align.paper_a[0]).hypot(align.paper_b[1] - align.paper_a[1]);
        let dm = (align.machine_b[0] - align.machine_a[0])
            .hypot(align.machine_b[1] - align.machine_a[1]);
        if dp < 5.0 || dm < 5.0 {
            return Err(invalid("两点对齐基准点间距须不小于 5 mm"));
        }
        if ((dm / dp) - 1.0).abs() > 0.03 {
            return Err(invalid("两点对齐实测间距与纸面间距偏差超过 3%，请重新测量"));
        }
    }
    Ok(())
}

#[derive(Clone, Copy)]
pub(super) struct Transform {
    cos: f64,
    sin: f64,
    pivot: [f64; 2],
    tx: f64,
    ty: f64,
    clamp_sheet: Option<[f64; 2]>,
}

impl Transform {
    pub(super) fn from_parts(
        width_mm: f64,
        height_mm: f64,
        offset_mm: [f64; 2],
        angle_deg: f64,
        two_point_align: Option<TwoPointAlign>,
    ) -> Self {
        if let Some(align) = two_point_align {
            let pv = [
                align.paper_b[0] - align.paper_a[0],
                align.paper_b[1] - align.paper_a[1],
            ];
            let mv = [
                align.machine_b[0] - align.machine_a[0],
                align.machine_b[1] - align.machine_a[1],
            ];
            let ap = pv[1].atan2(pv[0]);
            let am = mv[1].atan2(mv[0]);
            let (sin, cos) = (am - ap).sin_cos();
            let pm = [
                0.5 * (align.paper_a[0] + align.paper_b[0]),
                0.5 * (align.paper_a[1] + align.paper_b[1]),
            ];
            let mm = [
                0.5 * (align.machine_a[0] + align.machine_b[0]),
                0.5 * (align.machine_a[1] + align.machine_b[1]),
            ];
            return Self {
                cos,
                sin,
                pivot: pm,
                tx: mm[0],
                ty: mm[1],
                clamp_sheet: None,
            };
        }
        let identity = offset_mm == [0.0, 0.0] && angle_deg == 0.0;
        let (sin, cos) = angle_deg.to_radians().sin_cos();
        Self {
            cos,
            sin,
            pivot: [0.0, 0.0],
            tx: offset_mm[0],
            ty: offset_mm[1],
            clamp_sheet: identity.then_some([width_mm, height_mm]),
        }
    }

    fn from_config(width_mm: f64, height_mm: f64, config: &GcodeConfig) -> Self {
        Self::from_parts(
            width_mm,
            height_mm,
            config.offset_mm,
            config.angle_deg,
            config.two_point_align,
        )
    }

    pub(super) fn apply(&self, [x, y]: [f64; 2], height_mm: f64, origin: GcodeOrigin) -> [f64; 2] {
        let base = match origin {
            GcodeOrigin::BottomLeft => [x, y],
            GcodeOrigin::TopLeft => [x, height_mm - y],
        };
        if let Some([w, h]) = self.clamp_sheet {
            return [base[0].clamp(0.0, w), base[1].clamp(0.0, h)];
        }
        let dx = base[0] - self.pivot[0];
        let dy = base[1] - self.pivot[1];
        [
            self.tx + self.cos * dx - self.sin * dy,
            self.ty + self.sin * dx + self.cos * dy,
        ]
    }
}

/// Oriented framing quad (closed 5-point loop) in machine coordinates.
/// Matches the unrotated axis-aligned rectangle byte-for-byte when
/// `angle_deg == 0.0` and `two_point_align.is_none()`, and rotates with the
/// sheet when skewed.
pub(super) fn framing_quad_with_transform(
    project: &Project,
    tf: &Transform,
    origin: GcodeOrigin,
) -> Option<[[f64; 2]; 5]> {
    let [sx0, sy0, sx1, sy1] = project.ink_bbox_bottom_left_mm()?;
    let raw = match origin {
        GcodeOrigin::BottomLeft => [[sx0, sy0], [sx1, sy0], [sx1, sy1], [sx0, sy1], [sx0, sy0]],
        GcodeOrigin::TopLeft => [[sx0, sy1], [sx1, sy1], [sx1, sy0], [sx0, sy0], [sx0, sy1]],
    };
    let map = |pt: [f64; 2]| {
        let [x, y] = tf.apply(pt, project.height_mm, origin);
        [round_mm(x), round_mm(y)]
    };
    Some([
        map(raw[0]),
        map(raw[1]),
        map(raw[2]),
        map(raw[3]),
        map(raw[4]),
    ])
}

fn framing_quad(project: &Project, config: &GcodeConfig) -> Option<[[f64; 2]; 5]> {
    let tf = Transform::from_config(project.width_mm, project.height_mm, config);
    framing_quad_with_transform(project, &tf, config.origin)
}

fn transformed_bounds(project: &Project, config: &GcodeConfig) -> Option<[f64; 4]> {
    let tf = Transform::from_config(project.width_mm, project.height_mm, config);
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    );
    for s in &project.strokes {
        for &pt in &s.pts {
            let [x, y] = tf.apply(pt, project.height_mm, config.origin);
            min_x = min_x.min(x);
            min_y = min_y.min(y);
            max_x = max_x.max(x);
            max_y = max_y.max(y);
        }
    }
    min_x.is_finite().then_some([
        round_mm(min_x),
        round_mm(min_y),
        round_mm(max_x),
        round_mm(max_y),
    ])
}

pub(super) fn check_bounds(project: &Project, config: &GcodeConfig) -> Result<()> {
    let Some([bw, bh]) = config.bed_mm else {
        return Ok(());
    };
    let Some([mut min_x, mut min_y, mut max_x, mut max_y]) = transformed_bounds(project, config)
    else {
        return Ok(());
    };
    let is_framing = matches!(config.mode, GcodeMode::Frame | GcodeMode::FrameThenPause);
    if is_framing && let Some(quad) = framing_quad(project, config) {
        for [qx, qy] in quad {
            min_x = min_x.min(qx);
            min_y = min_y.min(qy);
            max_x = max_x.max(qx);
            max_y = max_y.max(qy);
        }
    }
    const EPS: f64 = 1e-4;
    if min_x < -EPS || min_y < -EPS || max_x > bw + EPS || max_y > bh + EPS {
        let label = if is_framing {
            "变换后墨迹/框定包围盒"
        } else {
            "变换后墨迹包围盒"
        };
        return Err(Error::new(
            "writerstudio_size",
            format!(
                "{label} ({:.2}..{:.2}, {:.2}..{:.2}) mm 超出机床行程 {} x {} mm",
                min_x, max_x, min_y, max_y, bw, bh
            ),
        ));
    }
    Ok(())
}

fn seg_duration(dist_mm: f64, feed_mm_min: f64, accel_mm_s2: f64) -> f64 {
    if dist_mm <= 1e-6 {
        return 0.0;
    }
    let v = (feed_mm_min / 60.0).max(0.1);
    let a = accel_mm_s2.max(1.0);
    let ramp_dist = (v * v) / a;
    if dist_mm < ramp_dist {
        2.0 * (dist_mm / a).sqrt()
    } else {
        (dist_mm / v) + (v / a)
    }
}

fn lift_cycle_seconds(lift: PenLift) -> f64 {
    match lift {
        PenLift::ZAxis {
            pen_up_mm,
            pen_down_mm,
            z_feed_mm_min,
            z_pressure_mm,
            ..
        } => {
            let dz = (pen_up_mm - (pen_down_mm - z_pressure_mm * 0.5)).abs();
            2.0 * dz / (z_feed_mm_min / 60.0).max(0.1)
        }
        PenLift::Servo { dwell_ms, .. } => 2.0 * (f64::from(dwell_ms) / 1000.0 + 0.02),
    }
}

fn corner_feed(
    pts: &[[f64; 2]],
    i: usize,
    total: f64,
    base_feed: f64,
    corner_slowdown: bool,
) -> f64 {
    let mut feed = base_feed;
    if corner_slowdown {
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
    feed
}

fn framing_seconds(project: &Project, config: &GcodeConfig) -> f64 {
    let Some(corners) = framing_quad(project, config) else {
        return 0.0;
    };
    let park = config.park_mm.unwrap_or([0.0, 0.0]);
    let travel_f = config.travel_feed_mm_min.unwrap_or(3000.0);
    let mut secs = seg_duration(
        corners[0][0].hypot(corners[0][1]),
        travel_f,
        config.accel_mm_s2,
    );
    for w in corners.windows(2) {
        secs += seg_duration(
            (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]),
            travel_f,
            config.accel_mm_s2,
        );
    }
    if config.mode == GcodeMode::Frame {
        secs += seg_duration(
            (corners[4][0] - park[0]).hypot(corners[4][1] - park[1]),
            travel_f,
            config.accel_mm_s2,
        );
    }
    secs
}

// Match `Project::air_travel_mm()` and docs/writerstudio.md: excludes the initial
// move from machine origin to the first point and the final return to park.
pub(super) fn effective_travel_mm(project: &Project, config: &GcodeConfig) -> [f64; 2] {
    if config.mode == GcodeMode::Frame {
        let Some(quad) = framing_quad(project, config) else {
            return [0.0, 0.0];
        };
        let air = quad
            .windows(2)
            .map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]))
            .sum();
        return [0.0, air];
    }
    let park = config.park_mm.unwrap_or([0.0, 0.0]);
    let tf = Transform::from_config(project.width_mm, project.height_mm, config);
    let mut pen_down = 0.0_f64;
    let mut air = 0.0_f64;
    let mut first_start: Option<[f64; 2]> = None;
    let mut prev_meta: Option<([u8; 3], [f64; 2], f64, bool)> = None;
    for idx in stroke_order(&project.strokes, config.multi_pen) {
        let stroke = &project.strokes[idx];
        if stroke.pts.len() < 2 {
            continue;
        }
        let pts: Vec<[f64; 2]> = stroke
            .pts
            .iter()
            .map(|&p| tf.apply(p, project.height_mm, config.origin))
            .collect();
        let len = stroke_total_len(&pts);
        if first_start.is_none() {
            first_start = Some(pts[0]);
        }
        if let Some((pc, pe, pl, pd)) = prev_meta {
            if should_chain(
                config,
                pc,
                pe,
                pl,
                pd,
                stroke.color,
                pts[0],
                len,
                stroke.is_dot_dab,
            ) {
                pen_down += (pts[0][0] - pe[0]).hypot(pts[0][1] - pe[1]);
            } else if config.multi_pen == MultiPenMode::PauseOnColor && pc != stroke.color {
                air += (pe[0] - park[0]).hypot(pe[1] - park[1])
                    + (pts[0][0] - park[0]).hypot(pts[0][1] - park[1]);
            } else {
                air += (pts[0][0] - pe[0]).hypot(pts[0][1] - pe[1]);
            }
        }
        pen_down += len;
        prev_meta = Some((stroke.color, *pts.last().unwrap(), len, stroke.is_dot_dab));
    }
    if config.mode == GcodeMode::FrameThenPause
        && let Some(quad) = framing_quad(project, config)
    {
        for w in quad.windows(2) {
            air += (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
        }
        if let Some(start) = first_start {
            air += (start[0] - quad[4][0]).hypot(start[1] - quad[4][1]);
        }
    }
    [pen_down, air]
}

pub(super) const DOT_LEN_THRESHOLD_MM: f64 = 0.45;

pub(super) fn stroke_order(strokes: &[Stroke], multi_pen: MultiPenMode) -> Vec<usize> {
    if multi_pen == MultiPenMode::SinglePen {
        return (0..strokes.len()).collect();
    }
    let mut palette: Vec<[u8; 3]> = Vec::new();
    let mut groups: Vec<Vec<usize>> = Vec::new();
    for (idx, stroke) in strokes.iter().enumerate() {
        if stroke.pts.len() < 2 {
            continue;
        }
        let pos = palette
            .iter()
            .position(|&c| c == stroke.color)
            .unwrap_or_else(|| {
                palette.push(stroke.color);
                groups.push(Vec::new());
                palette.len() - 1
            });
        groups[pos].push(idx);
    }
    groups.into_iter().flatten().collect()
}

fn stroke_total_len(pts: &[[f64; 2]]) -> f64 {
    pts.windows(2)
        .map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]))
        .sum()
}

#[allow(clippy::too_many_arguments)]
fn should_chain(
    config: &GcodeConfig,
    prev_color: [u8; 3],
    prev_end: [f64; 2],
    prev_len: f64,
    prev_is_dot: bool,
    cur_color: [u8; 3],
    cur_start: [f64; 2],
    cur_len: f64,
    cur_is_dot: bool,
) -> bool {
    if config.merge_gap_mm <= 0.0 {
        return false;
    }
    if config.multi_pen == MultiPenMode::PauseOnColor && prev_color != cur_color {
        return false;
    }
    if config.dot_dwell_ms > 0
        && (prev_is_dot
            || cur_is_dot
            || prev_len <= DOT_LEN_THRESHOLD_MM
            || cur_len <= DOT_LEN_THRESHOLD_MM)
    {
        return false;
    }
    (cur_start[0] - prev_end[0]).hypot(cur_start[1] - prev_end[1]) <= config.merge_gap_mm
}

fn stroke_timing_schedule(
    project: &Project,
    config: &GcodeConfig,
    record_starts: bool,
) -> (Vec<f64>, f64) {
    if config.mode == GcodeMode::Frame {
        return (Vec::new(), framing_seconds(project, config));
    }
    let park = config.park_mm.unwrap_or([0.0, 0.0]);
    let tf = Transform::from_config(project.width_mm, project.height_mm, config);
    let travel_f = config.travel_feed_mm_min.unwrap_or(3000.0);
    let lift_s = lift_cycle_seconds(config.lift);
    let mut total_s = if config.mode == GcodeMode::FrameThenPause {
        framing_seconds(project, config)
    } else {
        0.0
    };
    let mut cursor = if config.mode == GcodeMode::FrameThenPause {
        framing_quad(project, config).map_or([0.0, 0.0], |q| q[4])
    } else {
        [0.0_f64, 0.0]
    };
    let mut active_color: Option<[u8; 3]> = None;
    let mut prev_meta: Option<([u8; 3], [f64; 2], f64, bool)> = None;
    let mut starts = if record_starts {
        Vec::with_capacity(project.strokes.len())
    } else {
        Vec::new()
    };
    for idx in stroke_order(&project.strokes, config.multi_pen) {
        let stroke = &project.strokes[idx];
        if stroke.pts.len() < 2 {
            continue;
        }
        let pts: Vec<[f64; 2]> = stroke
            .pts
            .iter()
            .map(|&p| tf.apply(p, project.height_mm, config.origin))
            .collect();
        let len = stroke_total_len(&pts);
        let chained = prev_meta.is_some_and(|(pc, pe, pl, pd)| {
            should_chain(
                config,
                pc,
                pe,
                pl,
                pd,
                stroke.color,
                pts[0],
                len,
                stroke.is_dot_dab,
            )
        });
        if config.multi_pen == MultiPenMode::PauseOnColor {
            if active_color.is_some_and(|c| c != stroke.color) {
                total_s += seg_duration(
                    (cursor[0] - park[0]).hypot(cursor[1] - park[1]),
                    travel_f,
                    config.accel_mm_s2,
                );
                cursor = park;
            }
            active_color = Some(stroke.color);
        }
        if record_starts {
            starts.push(total_s);
        }
        let air = (pts[0][0] - cursor[0]).hypot(pts[0][1] - cursor[1]);
        if chained {
            total_s += seg_duration(air, config.draw_feed_mm_min, config.accel_mm_s2);
        } else {
            total_s += seg_duration(air, travel_f, config.accel_mm_s2) + lift_s;
            if config.dot_dwell_ms > 0 && (stroke.is_dot_dab || len <= DOT_LEN_THRESHOLD_MM) {
                total_s += f64::from(config.dot_dwell_ms) / 1000.0;
            }
        }
        for i in 1..pts.len() {
            let d = (pts[i][0] - pts[i - 1][0]).hypot(pts[i][1] - pts[i - 1][1]);
            let feed = corner_feed(
                &pts,
                i,
                len,
                config.draw_feed_mm_min,
                config.corner_slowdown,
            );
            total_s += seg_duration(d, feed, config.accel_mm_s2);
        }
        cursor = *pts.last().unwrap();
        prev_meta = Some((stroke.color, cursor, len, stroke.is_dot_dab));
    }
    total_s += seg_duration(
        (cursor[0] - park[0]).hypot(cursor[1] - park[1]),
        travel_f,
        config.accel_mm_s2,
    );
    (starts, total_s)
}

pub(super) fn estimate_duration_seconds(project: &Project, config: &GcodeConfig) -> f64 {
    stroke_timing_schedule(project, config, false).1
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

fn fmt_duration(seconds: f64) -> String {
    let rounded = seconds.max(0.0).round() as u64;
    let mins = rounded / 60;
    let secs = rounded % 60;
    if mins > 0 {
        format!("{mins}m {secs:02}s ({rounded}s)")
    } else {
        format!("{secs}s")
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
    taper_entry: bool,
    taper_exit: bool,
) -> (Vec<[f64; 2]>, Vec<f64>, Vec<f64>) {
    let mut cum = vec![0.0; pts.len()];
    for i in 1..pts.len() {
        let d = (pts[i][0] - pts[i - 1][0]).hypot(pts[i][1] - pts[i - 1][1]);
        cum[i] = cum[i - 1] + d;
    }
    let total = *cum.last().unwrap_or(&0.0);
    if taper_mm <= 0.0 || total < 1e-6 || (!taper_entry && !taper_exit) {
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
            for (enabled, target) in [(taper_entry, entry_end), (taper_exit, exit_start)] {
                if enabled && target > s0 + 1e-4 && target < s1 - 1e-4 {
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

fn taper_ramp_chained(
    s: f64,
    total: f64,
    taper_mm: f64,
    taper_entry: bool,
    taper_exit: bool,
) -> f64 {
    if taper_mm <= 0.0 || total < 1e-6 || (!taper_entry && !taper_exit) {
        return 1.0;
    }
    let span = taper_mm.min(total * 0.45).max(1e-6);
    let entry = if taper_entry {
        (s / span).clamp(0.0, 1.0)
    } else {
        1.0
    };
    let exit = if taper_exit {
        ((total - s) / span).clamp(0.0, 1.0)
    } else {
        1.0
    };
    0.25 + 0.75 * entry.min(exit)
}

fn write_dwell(out: &mut impl Write, dwell_ms: u16, dialect: ServoDialect) -> io::Result<()> {
    if dwell_ms == 0 {
        return Ok(());
    }
    match dialect {
        ServoDialect::MarlinM280 | ServoDialect::KlipperSetServo => writeln!(out, "G4 P{dwell_ms}"),
        ServoDialect::GrblM3 | ServoDialect::LaserM3M5 | ServoDialect::GrblHalM68 => {
            writeln!(out, "G4 P{}", fmt_num(f64::from(dwell_ms) / 1000.0))
        }
    }
}

fn write_pen_up(out: &mut impl Write, lift: PenLift) -> io::Result<()> {
    match lift {
        PenLift::ZAxis { pen_up_mm, .. } => writeln!(out, "G0 Z{}", fmt_num(pen_up_mm)),
        PenLift::Servo {
            pen_up_pwm,
            dwell_ms,
            dialect,
            servo_pin,
            ..
        } => {
            match dialect {
                ServoDialect::GrblM3 => writeln!(out, "M3 S{pen_up_pwm}")?,
                ServoDialect::LaserM3M5 => writeln!(out, "M5")?,
                ServoDialect::MarlinM280 => writeln!(out, "M280 P{servo_pin} S{pen_up_pwm}")?,
                ServoDialect::KlipperSetServo => {
                    writeln!(out, "SET_SERVO SERVO=pen ANGLE={pen_up_pwm}")?
                }
                ServoDialect::GrblHalM68 => writeln!(out, "M68 E{servo_pin} Q{pen_up_pwm}")?,
            }
            write_dwell(out, dwell_ms, dialect)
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
            dialect,
            servo_pin,
            ..
        } => {
            match dialect {
                ServoDialect::GrblM3 | ServoDialect::LaserM3M5 => {
                    writeln!(out, "M3 S{pen_down_pwm}")?
                }
                ServoDialect::MarlinM280 => writeln!(out, "M280 P{servo_pin} S{pen_down_pwm}")?,
                ServoDialect::KlipperSetServo => {
                    writeln!(out, "SET_SERVO SERVO=pen ANGLE={pen_down_pwm}")?
                }
                ServoDialect::GrblHalM68 => writeln!(out, "M68 E{servo_pin} Q{pen_down_pwm}")?,
            }
            write_dwell(out, dwell_ms, dialect)
        }
    }
}

fn write_travel(
    out: &mut impl Write,
    pt: [f64; 2],
    travel_feed: Option<f64>,
    last_feed: &mut Option<f64>,
) -> io::Result<()> {
    if let Some(travel_f) = travel_feed {
        writeln!(
            out,
            "G1 X{} Y{} F{}",
            fmt_num(pt[0]),
            fmt_num(pt[1]),
            fmt_num(travel_f)
        )?;
        *last_feed = Some(travel_f);
    } else {
        writeln!(out, "G0 X{} Y{}", fmt_num(pt[0]), fmt_num(pt[1]))?;
    }
    Ok(())
}

fn write_framing_rect(
    out: &mut impl Write,
    corners: [[f64; 2]; 5],
    travel_feed: Option<f64>,
    last_feed: &mut Option<f64>,
) -> io::Result<()> {
    writeln!(out, "; Pen-up dry-run framing rectangle")?;
    for pt in corners {
        write_travel(out, pt, travel_feed, last_feed)?;
    }
    Ok(())
}

fn write_m117(
    out: &mut impl Write,
    primary: String,
    fallback: impl FnOnce() -> String,
) -> io::Result<()> {
    let msg = if primary.len() <= 16 {
        primary
    } else {
        let mut fb = fallback();
        fb.truncate(16);
        fb
    };
    writeln!(out, "M117 {msg}")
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
    let mode_tag = match config.mode {
        GcodeMode::Plot => "plot",
        GcodeMode::Frame => "frame",
        GcodeMode::FrameThenPause => "frame_then_pause",
    };
    let is_klipper = matches!(
        config.lift,
        PenLift::Servo {
            dialect: ServoDialect::KlipperSetServo,
            ..
        }
    );
    let firmware_tag = match config.lift {
        PenLift::Servo {
            dialect: ServoDialect::MarlinM280,
            ..
        } => "Marlin",
        PenLift::Servo {
            dialect: ServoDialect::KlipperSetServo,
            ..
        } => "Klipper",
        PenLift::Servo {
            dialect: ServoDialect::GrblHalM68,
            ..
        } => "grblHAL",
        _ => "GRBL",
    };
    let lift_tag = match config.lift {
        PenLift::ZAxis { .. } => "z_axis",
        PenLift::Servo {
            dialect: ServoDialect::GrblM3,
            ..
        } => "servo_pwm",
        PenLift::Servo {
            dialect: ServoDialect::LaserM3M5,
            ..
        } => "laser_m3_m5",
        PenLift::Servo {
            dialect: ServoDialect::MarlinM280,
            ..
        } => "marlin_m280",
        PenLift::Servo {
            dialect: ServoDialect::KlipperSetServo,
            ..
        } => "klipper_set_servo",
        PenLift::Servo {
            dialect: ServoDialect::GrblHalM68,
            ..
        } => "grblhal_m68",
    };
    let [park_x, park_y] = config.park_mm.unwrap_or([0.0, 0.0]);
    let pause_cmd = if is_klipper { "PAUSE" } else { "M0" };
    let bounds = transformed_bounds(project, config).unwrap_or([0.0, 0.0, 0.0, 0.0]);
    let [pen_travel_mm, air_travel_mm] = effective_travel_mm(project, config);
    let (stroke_starts, est_secs) = stroke_timing_schedule(
        project,
        config,
        matches!(config.progress, GcodeProgress::M73 | GcodeProgress::Lcd),
    );

    writeln!(out, "; Panache Offline {firmware_tag} G-code")?;
    writeln!(
        out,
        "; Sheet: {} x {} mm, pen={} mm, origin={origin_tag}",
        fmt_num(project.width_mm),
        fmt_num(project.height_mm),
        fmt_num(pen_mm)
    )?;
    writeln!(
        out,
        "; Lift: {lift_tag}, mode={mode_tag}, strokes={}",
        project.stroke_count()
    )?;
    if let Some(sr) = project.stroke_range() {
        writeln!(
            out,
            "; Stroke range: {}..{} ({}/{})",
            sr.start, sr.end, sr.selected_strokes, sr.total_strokes
        )?;
    }
    writeln!(
        out,
        "; Bounds: {}..{}, {}..{} mm",
        fmt_num(bounds[0]),
        fmt_num(bounds[2]),
        fmt_num(bounds[1]),
        fmt_num(bounds[3])
    )?;
    if let Some([px, py]) = config.park_mm {
        writeln!(out, "; Park: {}, {} mm", fmt_num(px), fmt_num(py))?;
    }
    writeln!(
        out,
        "; Travel: pen_down={} mm, air={} mm",
        fmt_num(pen_travel_mm),
        fmt_num(air_travel_mm)
    )?;
    writeln!(out, "; Est. time: {}", fmt_duration(est_secs))?;
    writeln!(out, "; Offline only: verify origin, pen height & travel.")?;
    writeln!(out, "G21")?;
    writeln!(out, "G90")?;
    write_pen_up(&mut out, config.lift)?;

    let mut last_feed: Option<f64> = None;
    let mut last_m73: Option<(u8, u64)> = None;
    if matches!(config.mode, GcodeMode::Frame | GcodeMode::FrameThenPause) {
        let has_drawable = config.mode == GcodeMode::FrameThenPause
            && project.strokes.iter().any(|s| s.pts.len() >= 2);
        if has_drawable && matches!(config.progress, GcodeProgress::M73 | GcodeProgress::Lcd) {
            let init_rem = (est_secs.max(0.0) / 60.0).ceil() as u64;
            writeln!(out, "M73 P0 R{init_rem}")?;
            last_m73 = Some((0, init_rem));
        }
        if let Some(quad) = framing_quad(project, config) {
            write_framing_rect(&mut out, quad, config.travel_feed_mm_min, &mut last_feed)?;
        }
        if config.mode == GcodeMode::Frame {
            writeln!(out, "G0 X{} Y{}", fmt_num(park_x), fmt_num(park_y))?;
            if matches!(
                config.lift,
                PenLift::Servo {
                    dialect: ServoDialect::GrblM3 | ServoDialect::LaserM3M5,
                    ..
                }
            ) {
                writeln!(out, "M5")?;
            }
            if !is_klipper {
                writeln!(out, "M2")?;
            }
            return Ok(());
        }
        writeln!(out, "; Verify paper alignment, then resume")?;
        if has_drawable && config.progress == GcodeProgress::Lcd {
            writeln!(out, "M117 Check frame")?;
        }
        writeln!(out, "{pause_cmd}")?;
        last_feed = None;
    }

    let tf = Transform::from_config(project.width_mm, project.height_mm, config);
    let dynamic_z = matches!(
        config.lift,
        PenLift::ZAxis { z_pressure_mm, .. } if z_pressure_mm > 0.0
    );

    let taper_mm = match config.lift {
        PenLift::ZAxis {
            z_pressure_mm,
            taper_mm,
            ..
        } if z_pressure_mm > 0.0 => taper_mm,
        _ => 0.0,
    };
    struct Ordered<'a> {
        orig_idx: usize,
        stroke: &'a Stroke,
        raw_pts: Vec<[f64; 2]>,
        total: f64,
    }
    let ordered: Vec<Ordered<'_>> = stroke_order(&project.strokes, config.multi_pen)
        .into_iter()
        .filter_map(|orig_idx| {
            let stroke = &project.strokes[orig_idx];
            if stroke.pts.len() < 2 {
                return None;
            }
            let raw_pts: Vec<[f64; 2]> = stroke
                .pts
                .iter()
                .map(|&pt| tf.apply(pt, project.height_mm, config.origin))
                .collect();
            let total = stroke_total_len(&raw_pts);
            Some(Ordered {
                orig_idx,
                stroke,
                raw_pts,
                total,
            })
        })
        .collect();
    let chained_prev: Vec<bool> = (0..ordered.len())
        .map(|k| {
            k > 0 && {
                let p = &ordered[k - 1];
                let c = &ordered[k];
                should_chain(
                    config,
                    p.stroke.color,
                    *p.raw_pts.last().unwrap(),
                    p.total,
                    p.stroke.is_dot_dab,
                    c.stroke.color,
                    c.raw_pts[0],
                    c.total,
                    c.stroke.is_dot_dab,
                )
            }
        })
        .collect();
    let global_total = if let Some(sr) = project.stroke_range() {
        sr.total_strokes
    } else if config.multi_pen == MultiPenMode::PauseOnColor {
        ordered.len()
    } else {
        project.strokes.len()
    };

    let mut active_color: Option<[u8; 3]> = None;
    let mut pen_changes = 0usize;
    let mut prev_end: Option<[f64; 2]> = None;
    let mut last_lcd_pct: Option<u8> = None;
    let width_range = if dynamic_z {
        super::plotter_json::page_width_range(&project.strokes)
    } else {
        None
    };
    for (k, item) in ordered.iter().enumerate() {
        let stroke = item.stroke;
        let from_prev = chained_prev[k];
        let to_next = k + 1 < ordered.len() && chained_prev[k + 1];
        let mut emitted_pen1_lcd = false;
        if config.multi_pen == MultiPenMode::PauseOnColor && active_color != Some(stroke.color) {
            pen_changes += 1;
            let [r, g, b] = stroke.color;
            if active_color.is_some() {
                writeln!(out, "G0 X{} Y{}", fmt_num(park_x), fmt_num(park_y))?;
                writeln!(out, "; Pen {pen_changes} -> #{r:02x}{g:02x}{b:02x}")?;
                if config.progress == GcodeProgress::Lcd {
                    write_m117(
                        &mut out,
                        format!("Pen{pen_changes} #{r:02x}{g:02x}{b:02x}"),
                        || format!("Pen{pen_changes}"),
                    )?;
                }
                writeln!(out, "{pause_cmd}")?;
                last_feed = None;
            } else {
                writeln!(out, "; Pen 1: #{r:02x}{g:02x}{b:02x}")?;
                if config.progress == GcodeProgress::Lcd {
                    write_m117(&mut out, format!("Pen1 #{r:02x}{g:02x}{b:02x}"), || {
                        "Pen1".to_owned()
                    })?;
                    emitted_pen1_lcd = true;
                }
            }
            active_color = Some(stroke.color);
        }
        if config.progress != GcodeProgress::Off {
            let gid = if let Some(sr) = project.stroke_range() {
                sr.start + item.orig_idx
            } else if config.multi_pen == MultiPenMode::PauseOnColor {
                k + 1
            } else {
                item.orig_idx + 1
            };
            if from_prev {
                writeln!(out, "; Stroke {gid}/{global_total} (chain)")?;
            } else {
                writeln!(out, "; Stroke {gid}/{global_total}")?;
            }
            if matches!(config.progress, GcodeProgress::M73 | GcodeProgress::Lcd) {
                let elapsed_k = stroke_starts[k];
                let raw_pct = if est_secs <= 1e-6 {
                    0
                } else {
                    ((elapsed_k / est_secs) * 100.0).floor().clamp(0.0, 99.0) as u8
                };
                let raw_rem = ((est_secs - elapsed_k).max(0.0) / 60.0).ceil() as u64;
                let pct = raw_pct.max(last_m73.map_or(0, |(p, _)| p));
                let rem_min = raw_rem.min(last_m73.map_or(u64::MAX, |(_, r)| r));
                if last_m73 != Some((pct, rem_min)) {
                    writeln!(out, "M73 P{pct} R{rem_min}")?;
                    last_m73 = Some((pct, rem_min));
                }
                if config.progress == GcodeProgress::Lcd {
                    if emitted_pen1_lcd {
                        // Keep initial Pen1 color visible until progress advances by >=5%.
                        last_lcd_pct = Some(pct);
                    } else if !from_prev && (k == 0 || last_lcd_pct.is_none_or(|lp| pct >= lp + 5))
                    {
                        write_m117(&mut out, format!("S{gid}/{global_total} {pct}%"), || {
                            format!("S{gid} {pct}%")
                        })?;
                        last_lcd_pct = Some(pct);
                    }
                }
            }
        }
        let raw_press: Vec<f64> = if let Some((w_lo, w_hi)) = width_range {
            if stroke.kind == super::Kind::Centerline
                && let Some(ws) = stroke.widths.as_deref()
                && ws.len() == stroke.pts.len()
            {
                let span = w_hi - w_lo;
                ws.iter()
                    .map(|&w| {
                        if !w.is_finite() {
                            return 0.0;
                        }
                        let t = if span < 1e-6 {
                            0.5
                        } else {
                            ((w - w_lo) / span).clamp(0.0, 1.0)
                        };
                        t.powf(0.85)
                    })
                    .collect()
            } else {
                // Native geometry (or strokes without widths) on a pressure page stays at nominal pen_down_mm.
                vec![0.0; stroke.pts.len()]
            }
        } else {
            (0..stroke.pts.len())
                .map(|i| stroke_pressure(stroke, i))
                .collect()
        };
        let taper_entry = !from_prev;
        let taper_exit = !to_next;
        let (pts, press, cum) =
            subdivide_for_taper(&item.raw_pts, &raw_press, taper_mm, taper_entry, taper_exit);
        let total = *cum.last().unwrap_or(&0.0);

        if from_prev {
            let gap = prev_end.map_or(0.0, |pe| (pts[0][0] - pe[0]).hypot(pts[0][1] - pe[1]));
            if gap > 1e-6 {
                let feed = config.draw_feed_mm_min;
                let emit_f = last_feed.is_none_or(|prev| (prev - feed).abs() >= 1.0);
                if dynamic_z
                    && let PenLift::ZAxis {
                        pen_down_mm,
                        z_pressure_mm,
                        ..
                    } = config.lift
                {
                    let z = pen_down_mm - z_pressure_mm * press[0];
                    if emit_f {
                        writeln!(
                            out,
                            "G1 X{} Y{} Z{} F{}",
                            fmt_num(pts[0][0]),
                            fmt_num(pts[0][1]),
                            fmt_num(z),
                            fmt_num(feed)
                        )?;
                        last_feed = Some(feed);
                    } else {
                        writeln!(
                            out,
                            "G1 X{} Y{} Z{}",
                            fmt_num(pts[0][0]),
                            fmt_num(pts[0][1]),
                            fmt_num(z)
                        )?;
                    }
                } else if emit_f {
                    writeln!(
                        out,
                        "G1 X{} Y{} F{}",
                        fmt_num(pts[0][0]),
                        fmt_num(pts[0][1]),
                        fmt_num(feed)
                    )?;
                    last_feed = Some(feed);
                } else {
                    writeln!(out, "G1 X{} Y{}", fmt_num(pts[0][0]), fmt_num(pts[0][1]))?;
                }
            }
        } else {
            write_travel(&mut out, pts[0], config.travel_feed_mm_min, &mut last_feed)?;
            let entry_ramp = taper_ramp_chained(0.0, total, taper_mm, taper_entry, taper_exit);
            write_pen_down(&mut out, config.lift, press[0], entry_ramp)?;
            if config.dot_dwell_ms > 0 && (stroke.is_dot_dab || total <= DOT_LEN_THRESHOLD_MM) {
                let dwell_dialect = match config.lift {
                    PenLift::Servo { dialect, .. } => dialect,
                    PenLift::ZAxis { .. } => ServoDialect::GrblM3,
                };
                write_dwell(&mut out, config.dot_dwell_ms, dwell_dialect)?;
            }
            if matches!(config.lift, PenLift::ZAxis { .. }) {
                last_feed = None; // Next XY move re-emits draw feed after Z feed.
            }
        }

        for i in 1..pts.len() {
            let feed = corner_feed(
                &pts,
                i,
                total,
                config.draw_feed_mm_min,
                config.corner_slowdown,
            );
            let emit_f = last_feed.is_none_or(|prev| (prev - feed).abs() >= 1.0);
            if dynamic_z
                && let PenLift::ZAxis {
                    pen_down_mm,
                    z_pressure_mm,
                    taper_mm,
                    ..
                } = config.lift
            {
                let ramp = taper_ramp_chained(cum[i], total, taper_mm, taper_entry, taper_exit);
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
        prev_end = Some(*pts.last().unwrap());
        if !to_next {
            write_pen_up(&mut out, config.lift)?;
        }
    }

    if !ordered.is_empty() && matches!(config.progress, GcodeProgress::M73 | GcodeProgress::Lcd) {
        writeln!(out, "M73 P100 R0")?;
        if config.progress == GcodeProgress::Lcd {
            write_m117(
                &mut out,
                format!("Done {}/{global_total}", ordered.len()),
                || format!("Done {}", ordered.len()),
            )?;
        }
    }
    writeln!(out, "G0 X{} Y{}", fmt_num(park_x), fmt_num(park_y))?;
    if matches!(
        config.lift,
        PenLift::Servo {
            dialect: ServoDialect::GrblM3 | ServoDialect::LaserM3M5,
            ..
        }
    ) {
        writeln!(out, "M5")?;
    }
    if !is_klipper {
        writeln!(out, "M2")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::writerstudio::Kind;

    fn mk(pts: Vec<[f64; 2]>, color: [u8; 3]) -> Stroke {
        Stroke {
            pts,
            closed: false,
            kind: Kind::Centerline,
            pressure: Vec::new(),
            is_dot_dab: false,
            color,
            widths: None,
        }
    }

    #[test]
    fn merge_gap_chains_micro_gaps_and_respects_color_and_dot_dwell() {
        let proj = Project {
            width_mm: 100.0,
            height_mm: 100.0,
            strokes: vec![
                // Exact shared corner + 0.15 mm gap (same black pen)
                mk(vec![[10.0, 20.0], [20.0, 20.0]], [0, 0, 0]),
                mk(vec![[20.0, 20.0], [20.0, 10.0]], [0, 0, 0]),
                mk(vec![[20.15, 10.0], [10.0, 10.0]], [0, 0, 0]),
                // Short dot (0.20 mm) touching end of previous stroke
                mk(vec![[10.0, 10.0], [10.2, 10.0]], [0, 0, 0]),
                // Different color touching previous end
                mk(vec![[10.2, 10.0], [10.2, 20.0]], [200, 0, 0]),
            ],
            blocks: Vec::new(),
            page_meta: None,
        };
        let base_cfg = GcodeConfig {
            multi_pen: MultiPenMode::PauseOnColor,
            dot_dwell_ms: 80,
            ..GcodeConfig::default()
        };
        let mut base = Vec::new();
        write_gcode(&proj, 0.35, &base_cfg, &mut base).unwrap();
        let base_text = String::from_utf8(base).unwrap();
        let base_lifts = base_text.matches("G0 Z3\n").count();
        assert_eq!(base_lifts, 6); // header + 5 strokes

        let merged_cfg = GcodeConfig {
            merge_gap_mm: 0.25,
            ..base_cfg
        };
        let mut merged = Vec::new();
        write_gcode(&proj, 0.35, &merged_cfg, &mut merged).unwrap();
        let merged_text = String::from_utf8(merged).unwrap();
        let merged_lifts = merged_text.matches("G0 Z3\n").count();
        // First 3 strokes merge into 1 lift; short dot & red stroke remain separate.
        assert_eq!(merged_lifts, 4, "unexpected merged gcode:\n{merged_text}");
        assert!(merged_text.contains("G4 P0.08\n"));
        assert!(merged_text.contains("M0\n"));
        assert!(merged_text.contains("G1 X20.15 Y10\n"));
        assert!(
            estimate_duration_seconds(&proj, &merged_cfg)
                < estimate_duration_seconds(&proj, &base_cfg)
        );
        assert!(merged_text.is_ascii() && !merged_text.contains("-0"));
        assert!(merged_text.lines().all(|l| l.len() < 72));
        assert!(
            GcodeConfig {
                merge_gap_mm: -0.05,
                ..GcodeConfig::default()
            }
            .validate()
            .is_err()
        );
        assert!(
            GcodeConfig {
                merge_gap_mm: 1.01,
                ..GcodeConfig::default()
            }
            .validate()
            .is_err()
        );
    }

    #[test]
    fn merge_gap_zero_keeps_dynamic_z_taper_unchanged() {
        let proj = Project {
            width_mm: 80.0,
            height_mm: 80.0,
            strokes: vec![
                mk(vec![[10.0, 10.0], [20.0, 10.0]], [0, 0, 0]),
                mk(vec![[20.0, 10.0], [20.0, 20.0]], [0, 0, 0]),
            ],
            blocks: Vec::new(),
            page_meta: None,
        };
        let cfg = GcodeConfig {
            lift: PenLift::ZAxis {
                pen_up_mm: 3.0,
                pen_down_mm: 0.0,
                z_feed_mm_min: 600.0,
                z_pressure_mm: 0.4,
                taper_mm: 1.0,
            },
            merge_gap_mm: 0.2,
            ..GcodeConfig::default()
        };
        let mut out = Vec::new();
        write_gcode(&proj, 0.35, &cfg, &mut out).unwrap();
        let text = String::from_utf8(out).unwrap();
        assert_eq!(text.matches("G0 Z3\n").count(), 2); // header + final lift
        assert_eq!(text.matches("G1 Z").count(), 1);
    }

    fn parse_framing_points(gcode: &str) -> Vec<[f64; 2]> {
        let mut pts = Vec::new();
        let mut in_frame = false;
        for line in gcode.lines() {
            if line == "; Pen-up dry-run framing rectangle" {
                in_frame = true;
                continue;
            }
            if !in_frame {
                continue;
            }
            if !line.starts_with("G0 X") && !line.starts_with("G1 X") {
                break;
            }
            let mut x = None;
            let mut y = None;
            for tok in line.split_whitespace() {
                if let Some(v) = tok.strip_prefix('X') {
                    x = v.parse().ok();
                } else if let Some(v) = tok.strip_prefix('Y') {
                    y = v.parse().ok();
                }
            }
            pts.push([x.unwrap(), y.unwrap()]);
            if pts.len() == 5 {
                break;
            }
        }
        pts
    }

    #[test]
    fn skewed_framing_rotates_quad_checks_bed_and_matches_axis_aligned_when_unrotated() {
        let proj = Project {
            width_mm: 120.0,
            height_mm: 120.0,
            strokes: vec![
                mk(vec![[20.0, 20.0], [60.0, 20.0]], [0, 0, 0]),
                mk(vec![[60.0, 20.0], [60.0, 40.0]], [0, 0, 0]),
            ],
            blocks: Vec::new(),
            page_meta: None,
        };
        // Unrotated BottomLeft & TopLeft match axis-aligned corners exactly.
        for origin in [GcodeOrigin::BottomLeft, GcodeOrigin::TopLeft] {
            let cfg = GcodeConfig {
                origin,
                mode: GcodeMode::Frame,
                ..GcodeConfig::default()
            };
            let mut out = Vec::new();
            write_gcode(&proj, 0.35, &cfg, &mut out).unwrap();
            let pts = parse_framing_points(&String::from_utf8(out).unwrap());
            assert_eq!(pts.len(), 5);
            let [x0, y0, x1, y1] = transformed_bounds(&proj, &cfg).unwrap();
            assert_eq!(pts, vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1], [x0, y0]]);
        }

        // 30-degree angle_deg produces framing edges at 30° and 120°.
        let rot_cfg = GcodeConfig {
            mode: GcodeMode::FrameThenPause,
            offset_mm: [20.0, 20.0],
            angle_deg: 30.0,
            ..GcodeConfig::default()
        };
        let mut rot_out = Vec::new();
        write_gcode(&proj, 0.35, &rot_cfg, &mut rot_out).unwrap();
        let rot_text = String::from_utf8(rot_out).unwrap();
        let rot_pts = parse_framing_points(&rot_text);
        assert_eq!(rot_pts.len(), 5);
        let e0 = (rot_pts[1][1] - rot_pts[0][1])
            .atan2(rot_pts[1][0] - rot_pts[0][0])
            .to_degrees();
        let e1 = (rot_pts[2][1] - rot_pts[1][1])
            .atan2(rot_pts[2][0] - rot_pts[1][0])
            .to_degrees();
        assert!((e0 - 30.0).abs() < 0.2, "edge0 angle={e0}, pts={rot_pts:?}");
        assert!(
            (e1 - 120.0).abs() < 0.2,
            "edge1 angle={e1}, pts={rot_pts:?}"
        );
        assert_eq!(rot_pts[0], rot_pts[4]);
        assert!(rot_text.contains("M0\n"));

        // Two-point align (+30°): paper (20,20)->(60,20) mapped to machine (30,30)->(30+40cos30, 30+40sin30)
        let cos30 = 30.0_f64.to_radians().cos();
        let sin30 = 30.0_f64.to_radians().sin();
        let align = TwoPointAlign {
            paper_a: [20.0, 20.0],
            paper_b: [60.0, 20.0],
            machine_a: [30.0, 30.0],
            machine_b: [30.0 + 40.0 * cos30, 30.0 + 40.0 * sin30],
        };
        let align_cfg = GcodeConfig {
            mode: GcodeMode::FrameThenPause,
            two_point_align: Some(align),
            ..GcodeConfig::default()
        };
        let mut align_out = Vec::new();
        write_gcode(&proj, 0.35, &align_cfg, &mut align_out).unwrap();
        let align_pts = parse_framing_points(&String::from_utf8(align_out).unwrap());
        assert_eq!(align_pts.len(), 5);
        assert!((align_pts[0][0] - 30.0).abs() < 0.02);
        assert!((align_pts[0][1] - 30.0).abs() < 0.02);
        let ae0 = (align_pts[1][1] - align_pts[0][1])
            .atan2(align_pts[1][0] - align_pts[0][0])
            .to_degrees();
        assert!((ae0 - 30.0).abs() < 0.2, "align edge0 angle={ae0}");

        // L-shaped ink where corner (20, 40) has no stroke vertex, rotated so that framing corner exceeds bed_mm.
        let l_proj = Project {
            width_mm: 120.0,
            height_mm: 120.0,
            strokes: vec![mk(vec![[0.0, 0.0], [40.0, 0.0], [40.0, 40.0]], [0, 0, 0])],
            blocks: Vec::new(),
            page_meta: None,
        };
        // Rotate +45 deg around origin with offset (50, 10): ink max Y is 40*sqrt(2)=56.57 -> 66.57,
        // wait: corner (0, 40) rotates to (-28.28, 28.28) + (50, 10) = (21.72, 38.28) inside.
        // Instead use bed_mm tight to ink X range: ink min_x is (40,40)->(0,56.57)+(50,10)=(50,66.57),
        // (0,0)->(50,10), (40,0)->(78.28,38.28). Wait, missing corner is (0,40)->(21.72,38.28)!
        // Shift offset_mm to (25, 10): ink min_x = 25.0 >= 0, framing corner (0,40) has x = -3.28 < 0!
        let tight_cfg = GcodeConfig {
            mode: GcodeMode::FrameThenPause,
            offset_mm: [25.0, 10.0],
            angle_deg: 45.0,
            bed_mm: Some([100.0, 100.0]),
            ..GcodeConfig::default()
        };
        let err = check_bounds(&l_proj, &tight_cfg).unwrap_err();
        assert_eq!(err.code, "writerstudio_size");
        // Plot mode passes the same ink-only bed check because the empty corner is not inked.
        assert!(
            check_bounds(
                &l_proj,
                &GcodeConfig {
                    mode: GcodeMode::Plot,
                    ..tight_cfg
                }
            )
            .is_ok()
        );
    }

    #[test]
    fn effective_travel_reflects_frame_only_and_merge_gap() {
        let proj = Project {
            width_mm: 100.0,
            height_mm: 100.0,
            strokes: vec![
                mk(vec![[10.0, 10.0], [20.0, 10.0]], [0, 0, 0]),
                mk(vec![[20.2, 10.0], [30.2, 10.0]], [0, 0, 0]),
            ],
            blocks: Vec::new(),
            page_meta: None,
        };
        let frame_cfg = GcodeConfig {
            mode: GcodeMode::Frame,
            ..GcodeConfig::default()
        };
        let [frame_down, frame_air] = effective_travel_mm(&proj, &frame_cfg);
        assert_eq!(frame_down, 0.0);
        // Perimeter of [10,10]..[30.2,10] is 2 * 20.2 = 40.4 mm (excludes origin moves).
        assert!((frame_air - 40.4).abs() < 1e-6, "frame_air={frame_air}");
        let mut frame_out = Vec::new();
        write_gcode(&proj, 0.35, &frame_cfg, &mut frame_out).unwrap();
        let frame_text = String::from_utf8(frame_out).unwrap();
        assert!(
            frame_text.contains("; Travel: pen_down=0 mm, air=40.4 mm"),
            "frame_text:\n{frame_text}"
        );

        let pause_frame_cfg = GcodeConfig {
            mode: GcodeMode::FrameThenPause,
            ..GcodeConfig::default()
        };
        let [pf_down, pf_air] = effective_travel_mm(&proj, &pause_frame_cfg);
        assert!((pf_down - 20.0).abs() < 1e-6);
        // Frame perimeter (40.4) + quad[4] (10,10) -> first_start (10,10) (0) + gap (0.2).
        assert!((pf_air - 40.6).abs() < 1e-6, "pf_air={pf_air}");

        let color_proj = Project {
            width_mm: 100.0,
            height_mm: 100.0,
            strokes: vec![
                mk(vec![[10.0, 0.0], [20.0, 0.0]], [0, 0, 0]),
                mk(vec![[0.0, 15.0], [0.0, 25.0]], [200, 0, 0]),
            ],
            blocks: Vec::new(),
            page_meta: None,
        };
        let color_cfg = GcodeConfig {
            multi_pen: MultiPenMode::PauseOnColor,
            ..GcodeConfig::default()
        };
        let [c_down, c_air] = effective_travel_mm(&color_proj, &color_cfg);
        assert!((c_down - 20.0).abs() < 1e-6);
        // Mid-job swap returns (20,0)->(0,0) (20) then (0,0)->(0,15) (15).
        assert!((c_air - 35.0).abs() < 1e-6, "c_air={c_air}");

        let base_cfg = GcodeConfig::default();
        let [base_down, base_air] = effective_travel_mm(&proj, &base_cfg);
        assert!((base_down - 20.0).abs() < 1e-6);
        assert!((base_air - 0.2).abs() < 1e-6);

        let merged_cfg = GcodeConfig {
            merge_gap_mm: 0.3,
            ..base_cfg
        };
        let [merged_down, merged_air] = effective_travel_mm(&proj, &merged_cfg);
        assert!((merged_down - 20.2).abs() < 1e-6);
        assert!((merged_air - 0.0).abs() < 1e-6);
        let mut merged_out = Vec::new();
        write_gcode(&proj, 0.35, &merged_cfg, &mut merged_out).unwrap();
        let merged_text = String::from_utf8(merged_out).unwrap();
        assert!(
            merged_text.contains("; Travel: pen_down=20.2 mm, air=0 mm"),
            "merged_text:\n{merged_text}"
        );
    }

    #[test]
    fn expanded_dot_dab_preserves_dwell_and_skips_closed_extra_and_edge_overflow() {
        let closed_pts = vec![[10.0, 10.0], [10.05, 10.0], [10.05, 10.05], [10.0, 10.0]];
        let extra_pts = vec![[12.0, 10.0], [12.05, 10.0]];
        let mut proj = Project {
            width_mm: 50.0,
            height_mm: 50.0,
            strokes: vec![
                // Pinpoint dot at 0.50 mm gel pen expands past DOT_LEN_THRESHOLD_MM (0.45 mm).
                mk(vec![[20.0, 20.0], [20.04, 20.0]], [0, 0, 0]),
                // Adjacent stroke within merge_gap_mm = 0.5 mm must not chain onto the dot dab.
                mk(vec![[20.20, 20.0], [30.0, 20.0]], [0, 0, 0]),
                // Closed micro-loop stays untouched.
                Stroke {
                    pts: closed_pts.clone(),
                    closed: true,
                    kind: Kind::Centerline,
                    pressure: Vec::new(),
                    is_dot_dab: false,
                    color: [0, 0, 0],
                    widths: None,
                },
                // Kind::Extra pinpoint stroke stays untouched.
                Stroke {
                    pts: extra_pts.clone(),
                    closed: false,
                    kind: Kind::Extra,
                    pressure: Vec::new(),
                    is_dot_dab: false,
                    color: [0, 0, 0],
                    widths: None,
                },
                // Near-corner dot exercises rotated ellipse extent clamping.
                mk(vec![[0.005, 0.005], [0.02, 0.005]], [0, 0, 0]),
            ],
            blocks: Vec::new(),
            page_meta: None,
        };
        proj.expand_dot_dabs(0.50, 0.20).unwrap();

        let expanded_len = stroke_total_len(&proj.strokes[0].pts);
        assert!(
            proj.strokes[0].is_dot_dab && expanded_len > DOT_LEN_THRESHOLD_MM,
            "expected expanded dot dab > {DOT_LEN_THRESHOLD_MM} mm, got {expanded_len:.4} mm"
        );
        assert!(!proj.strokes[1].is_dot_dab);
        assert!(!proj.strokes[2].is_dot_dab && proj.strokes[2].pts == closed_pts);
        assert!(!proj.strokes[3].is_dot_dab && proj.strokes[3].pts == extra_pts);
        assert!(proj.strokes[4].is_dot_dab);

        // Rotated ellipse near (0,0) keeps distinct non-collapsed vertices inside page bounds.
        let corner_min_x = proj.strokes[4]
            .pts
            .iter()
            .map(|p| p[0])
            .fold(f64::INFINITY, f64::min);
        let corner_min_y = proj.strokes[4]
            .pts
            .iter()
            .map(|p| p[1])
            .fold(f64::INFINITY, f64::min);
        assert!(
            corner_min_x >= 0.001 && corner_min_y >= 0.001,
            "corner pts clipped below 0.001: {:?}",
            proj.strokes[4].pts
        );
        assert!(
            proj.strokes[4].pts.iter().filter(|p| p[0] <= 0.002).count() <= 1
                && proj.strokes[4].pts.iter().filter(|p| p[1] <= 0.002).count() <= 1,
            "rotated ellipse flattened against page edge: {:?}",
            proj.strokes[4].pts
        );

        let marlin_cfg = GcodeConfig {
            lift: PenLift::Servo {
                pen_up_pwm: 90,
                pen_down_pwm: 45,
                dwell_ms: 120,
                dialect: ServoDialect::MarlinM280,
                servo_pin: 0,
            },
            dot_dwell_ms: 80,
            merge_gap_mm: 0.5,
            ..GcodeConfig::default()
        };
        let mut marlin = Vec::new();
        write_gcode(&proj, 0.50, &marlin_cfg, &mut marlin).unwrap();
        let marlin_text = String::from_utf8(marlin).unwrap();
        // 2 expanded dot dabs (> 0.45 mm via is_dot_dab) + 2 untouched <= 0.45 mm closed/Extra strokes emit G4 P80.
        assert_eq!(marlin_text.matches("G4 P80\n").count(), 4, "{marlin_text}");
        assert_eq!(
            marlin_text.matches("M280 P0 S45\n").count(),
            5,
            "{marlin_text}"
        );
        let dot0_end = *proj.strokes[0].pts.last().unwrap();
        let stroke1_start = proj.strokes[1].pts[0];
        let gap = (stroke1_start[0] - dot0_end[0]).hypot(stroke1_start[1] - dot0_end[1]);
        assert!(gap <= 0.5, "test setup gap must be <= merge_gap_mm: {gap}");
        let [down_no_merge, air_no_merge] = effective_travel_mm(
            &proj,
            &GcodeConfig {
                merge_gap_mm: 0.0,
                ..marlin_cfg
            },
        );
        let [down_merge, air_merge] = effective_travel_mm(&proj, &marlin_cfg);
        assert!((down_merge - down_no_merge).abs() < 1e-6);
        assert!((air_merge - air_no_merge).abs() < 1e-6);
        let est_with_dwell = estimate_duration_seconds(&proj, &marlin_cfg);
        let est_unmerged_dwell = estimate_duration_seconds(
            &proj,
            &GcodeConfig {
                merge_gap_mm: 0.0,
                ..marlin_cfg
            },
        );
        let est_unmerged_no_dwell = estimate_duration_seconds(
            &proj,
            &GcodeConfig {
                merge_gap_mm: 0.0,
                dot_dwell_ms: 0,
                ..marlin_cfg
            },
        );
        let est_merged_no_dwell = estimate_duration_seconds(
            &proj,
            &GcodeConfig {
                dot_dwell_ms: 0,
                ..marlin_cfg
            },
        );
        assert!(
            (est_with_dwell - est_unmerged_dwell).abs() < 1e-6,
            "est_with_dwell={est_with_dwell}, est_unmerged_dwell={est_unmerged_dwell}"
        );
        assert!(
            ((est_with_dwell - est_unmerged_no_dwell) - 4.0 * 0.08).abs() < 1e-6,
            "est_with_dwell={est_with_dwell}, est_unmerged_no_dwell={est_unmerged_no_dwell}"
        );
        assert!(
            est_merged_no_dwell < est_unmerged_no_dwell - 0.2,
            "est_merged_no_dwell={est_merged_no_dwell}, est_unmerged_no_dwell={est_unmerged_no_dwell}"
        );
    }

    #[test]
    fn klipper_grblhal_dialects_and_park_mm_preserve_default_invariance() {
        let proj = Project {
            width_mm: 100.0,
            height_mm: 200.0,
            strokes: vec![
                mk(vec![[10.0, 20.0], [30.0, 20.0]], [0, 0, 0]),
                // Short punctuation dot (0.20 mm) in second color to exercise dot_dwell_ms.
                mk(vec![[10.0, 100.0], [10.2, 100.0]], [200, 35, 45]),
            ],
            blocks: Vec::new(),
            page_meta: None,
        };

        // Default park_mm: None omits `; Park:` and agrees identically with Some([0.0, 0.0]).
        let base_cfg = GcodeConfig {
            multi_pen: MultiPenMode::PauseOnColor,
            ..GcodeConfig::default()
        };
        let zero_park_cfg = GcodeConfig {
            park_mm: Some([0.0, 0.0]),
            ..base_cfg
        };
        let mut base_buf = Vec::new();
        write_gcode(&proj, 0.35, &base_cfg, &mut base_buf).unwrap();
        let base_txt = String::from_utf8(base_buf).unwrap();
        assert!(!base_txt.contains("; Park:"));
        assert!(base_txt.contains("; Panache Offline GRBL G-code\n"));
        assert!(base_txt.contains("G0 X0 Y0\n"));
        assert!(base_txt.contains("M0\n") && base_txt.contains("M2\n"));
        assert_eq!(
            effective_travel_mm(&proj, &base_cfg),
            effective_travel_mm(&proj, &zero_park_cfg)
        );
        assert!(
            (estimate_duration_seconds(&proj, &base_cfg)
                - estimate_duration_seconds(&proj, &zero_park_cfg))
            .abs()
                < 1e-9
        );

        // Klipper SET_SERVO / PAUSE / G4 ms / rear-bed park_mm (0, 180) with FrameThenPause.
        let klipper_cfg = GcodeConfig {
            lift: PenLift::Servo {
                pen_up_pwm: 30,
                pen_down_pwm: 90,
                dwell_ms: 120,
                dialect: ServoDialect::KlipperSetServo,
                servo_pin: 0,
            },
            mode: GcodeMode::FrameThenPause,
            multi_pen: MultiPenMode::PauseOnColor,
            dot_dwell_ms: 80,
            park_mm: Some([0.0, 180.0]),
            ..GcodeConfig::default()
        };
        klipper_cfg.validate().unwrap();
        let mut klipper_buf = Vec::new();
        write_gcode(&proj, 0.35, &klipper_cfg, &mut klipper_buf).unwrap();
        let klipper_txt = String::from_utf8(klipper_buf).unwrap();
        assert!(klipper_txt.contains("; Panache Offline Klipper G-code\n"));
        assert!(klipper_txt.contains("; Lift: klipper_set_servo"));
        assert!(klipper_txt.contains("; Park: 0, 180 mm\n"));
        assert!(klipper_txt.contains("SET_SERVO SERVO=pen ANGLE=30\n"));
        assert!(klipper_txt.contains("SET_SERVO SERVO=pen ANGLE=90\n"));
        assert!(klipper_txt.contains("G4 P120\n"));
        assert!(klipper_txt.contains("G4 P80\n"));
        assert_eq!(klipper_txt.matches("PAUSE\n").count(), 2); // FrameThenPause + pen swap
        assert_eq!(klipper_txt.matches("G0 X0 Y180\n").count(), 2); // swap + final park
        assert!(
            !klipper_txt.contains("\nM0\n")
                && !klipper_txt.contains("\nM5\n")
                && !klipper_txt.contains("\nM2\n")
        );
        assert!(
            klipper_txt.is_ascii()
                && !klipper_txt.contains("-0")
                && klipper_txt.lines().all(|l| l.len() < 72)
        );
        assert!(
            GcodeConfig {
                lift: PenLift::Servo {
                    pen_up_pwm: 181,
                    pen_down_pwm: 90,
                    dwell_ms: 100,
                    dialect: ServoDialect::KlipperSetServo,
                    servo_pin: 0,
                },
                ..GcodeConfig::default()
            }
            .validate()
            .is_err()
        );

        // grblHAL M68 E<port> Q<0..=100> with G4 in seconds, M0/M2, no M5.
        let hal_cfg = GcodeConfig {
            lift: PenLift::Servo {
                pen_up_pwm: 20,
                pen_down_pwm: 85,
                dwell_ms: 100,
                dialect: ServoDialect::GrblHalM68,
                servo_pin: 1,
            },
            multi_pen: MultiPenMode::PauseOnColor,
            ..GcodeConfig::default()
        };
        hal_cfg.validate().unwrap();
        let mut hal_buf = Vec::new();
        write_gcode(&proj, 0.35, &hal_cfg, &mut hal_buf).unwrap();
        let hal_txt = String::from_utf8(hal_buf).unwrap();
        assert!(hal_txt.contains("; Panache Offline grblHAL G-code\n"));
        assert!(hal_txt.contains("; Lift: grblhal_m68"));
        assert!(hal_txt.contains("M68 E1 Q20\n"));
        assert!(hal_txt.contains("M68 E1 Q85\n"));
        assert!(hal_txt.contains("G4 P0.1\n"));
        assert!(
            hal_txt.contains("M0\n") && hal_txt.contains("M2\n") && !hal_txt.contains("\nM5\n")
        );
        assert!(
            GcodeConfig {
                lift: PenLift::Servo {
                    pen_up_pwm: 101,
                    pen_down_pwm: 20,
                    dwell_ms: 100,
                    dialect: ServoDialect::GrblHalM68,
                    servo_pin: 0,
                },
                ..GcodeConfig::default()
            }
            .validate()
            .is_err()
        );
        assert!(
            GcodeConfig {
                lift: PenLift::Servo {
                    pen_up_pwm: 20,
                    pen_down_pwm: 80,
                    dwell_ms: 100,
                    dialect: ServoDialect::GrblHalM68,
                    servo_pin: 16,
                },
                ..GcodeConfig::default()
            }
            .validate()
            .is_err()
        );

        // Custom park_mm updates swap travel, Frame-mode end park, and duration accurately.
        let parked_swap = GcodeConfig {
            multi_pen: MultiPenMode::PauseOnColor,
            park_mm: Some([0.0, 180.0]),
            ..GcodeConfig::default()
        };
        let [_, swap_air_parked] = effective_travel_mm(&proj, &parked_swap);
        let expected_air =
            (30.0_f64 - 0.0).hypot(20.0 - 180.0) + (10.0_f64 - 0.0).hypot(100.0 - 180.0);
        assert!(
            (swap_air_parked - expected_air).abs() < 1e-6,
            "swap_air_parked={swap_air_parked}, expected={expected_air}"
        );
        assert!(
            estimate_duration_seconds(&proj, &parked_swap)
                > estimate_duration_seconds(&proj, &base_cfg)
        );
        let frame_park_cfg = GcodeConfig {
            mode: GcodeMode::Frame,
            park_mm: Some([0.0, 180.0]),
            ..GcodeConfig::default()
        };
        let mut frame_buf = Vec::new();
        write_gcode(&proj, 0.35, &frame_park_cfg, &mut frame_buf).unwrap();
        let frame_txt = String::from_utf8(frame_buf).unwrap();
        assert!(frame_txt.contains("G0 X0 Y180\n"));
        assert!(
            estimate_duration_seconds(&proj, &frame_park_cfg)
                > estimate_duration_seconds(
                    &proj,
                    &GcodeConfig {
                        mode: GcodeMode::Frame,
                        ..GcodeConfig::default()
                    }
                )
        );

        // park_mm bounds validation.
        for bad in [
            GcodeConfig {
                park_mm: Some([f64::NAN, 0.0]),
                ..GcodeConfig::default()
            },
            GcodeConfig {
                park_mm: Some([2001.0, 0.0]),
                ..GcodeConfig::default()
            },
            GcodeConfig {
                park_mm: Some([210.0, 0.0]),
                bed_mm: Some([200.0, 200.0]),
                ..GcodeConfig::default()
            },
        ] {
            assert!(bad.validate().is_err(), "expected error for {bad:?}");
        }

        // Serde alias "grblhal_m67" deserializes cleanly to GrblHalM68 and serializes as "grblhal_m68".
        let legacy_dialect: ServoDialect = serde_json::from_str(r#""grblhal_m67""#).unwrap();
        assert_eq!(legacy_dialect, ServoDialect::GrblHalM68);
        assert_eq!(
            serde_json::to_string(&legacy_dialect).unwrap(),
            r#""grblhal_m68""#
        );

        // 0-stroke empty project with custom park_mm emits G0 X0 Y180 and positive duration.
        let empty = Project {
            width_mm: 100.0,
            height_mm: 200.0,
            strokes: Vec::new(),
            blocks: Vec::new(),
            page_meta: None,
        };
        let empty_park = GcodeConfig {
            park_mm: Some([0.0, 180.0]),
            ..GcodeConfig::default()
        };
        let mut empty_buf = Vec::new();
        write_gcode(&empty, 0.35, &empty_park, &mut empty_buf).unwrap();
        let empty_txt = String::from_utf8(empty_buf).unwrap();
        assert!(empty_txt.contains("G0 X0 Y180\n"));
        assert!(estimate_duration_seconds(&empty, &empty_park) > 0.0);

        // Signed negative zero / tiny negative rounds cleanly to 0 without "-0".
        let neg_zero_cfg = GcodeConfig {
            park_mm: Some([-0.0, -0.0001]),
            ..GcodeConfig::default()
        };
        let mut nz_buf = Vec::new();
        write_gcode(&proj, 0.35, &neg_zero_cfg, &mut nz_buf).unwrap();
        let nz_txt = String::from_utf8(nz_buf).unwrap();
        assert!(nz_txt.contains("; Park: 0, 0 mm\n") && nz_txt.contains("G0 X0 Y0\n"));
        assert!(!nz_txt.contains("-0"));

        // SinglePen with custom park_mm keeps effective_travel_mm identical while updating duration.
        let sp_none = GcodeConfig::default();
        let sp_park = GcodeConfig {
            park_mm: Some([0.0, 180.0]),
            ..sp_none
        };
        assert_eq!(
            effective_travel_mm(&proj, &sp_none),
            effective_travel_mm(&proj, &sp_park)
        );
        // Last stroke ends at [10.2, 100.0], which is closer to [0.0, 180.0] (80.65 mm)
        // than [0.0, 0.0] (100.52 mm), and farther from [200.0, 200.0] (214.43 mm).
        let sp_far = GcodeConfig {
            park_mm: Some([200.0, 200.0]),
            ..sp_none
        };
        assert!(
            estimate_duration_seconds(&proj, &sp_park) < estimate_duration_seconds(&proj, &sp_none)
        );
        assert!(
            estimate_duration_seconds(&proj, &sp_far) > estimate_duration_seconds(&proj, &sp_none)
        );

        // KlipperSetServo in Frame mode emits park_mm without M2 or M5.
        let klipper_frame = GcodeConfig {
            lift: PenLift::Servo {
                pen_up_pwm: 30,
                pen_down_pwm: 90,
                dwell_ms: 120,
                dialect: ServoDialect::KlipperSetServo,
                servo_pin: 0,
            },
            mode: GcodeMode::Frame,
            park_mm: Some([0.0, 180.0]),
            ..GcodeConfig::default()
        };
        let mut kf_buf = Vec::new();
        write_gcode(&proj, 0.35, &klipper_frame, &mut kf_buf).unwrap();
        let kf_txt = String::from_utf8(kf_buf).unwrap();
        assert!(kf_txt.contains("G0 X0 Y180\n"));
        assert!(!kf_txt.contains("\nM2\n") && !kf_txt.contains("\nM5\n"));

        // FrameThenPause with travel_feed_mm_min re-emits F after pause.
        let tf_cfg = GcodeConfig {
            mode: GcodeMode::FrameThenPause,
            travel_feed_mm_min: Some(2400.0),
            park_mm: Some([0.0, 180.0]),
            ..GcodeConfig::default()
        };
        let mut tf_buf = Vec::new();
        write_gcode(&proj, 0.35, &tf_cfg, &mut tf_buf).unwrap();
        let tf_txt = String::from_utf8(tf_buf).unwrap();
        let after_pause = tf_txt.split("M0\n").nth(1).unwrap();
        assert!(after_pause.contains("G1 X10 Y20 F2400\n"), "{after_pause}");
    }

    #[test]
    fn gcode_progress_markers_m73_lcd_and_resume_closed_loop() {
        use super::super::{Book, Compensation, Kind, Mode, Options, StrokeRange};
        let mk = |pts: Vec<[f64; 2]>, color: [u8; 3], is_dot_dab: bool| Stroke {
            kind: Kind::Native,
            pressure: vec![200; pts.len()],
            color,
            is_dot_dab,
            pts,
            closed: false,
            widths: None,
        };
        let black = [20, 20, 20];
        let red = [200, 35, 45];
        let strokes = vec![
            mk(vec![[10.0, 20.0], [30.0, 20.0]], black, false),
            mk(vec![[30.15, 20.0], [50.0, 20.0]], black, false),
            mk(vec![[10.0, 40.0], [45.0, 40.0]], red, false),
            mk(vec![[10.0, 60.0], [45.0, 60.0]], black, false),
            mk(vec![[10.0, 80.0], [55.0, 80.0]], red, false),
            mk(vec![[10.0, 100.0], [60.0, 100.0]], black, false),
        ];
        let make_book = || {
            Book::from_test_project(
                Project {
                    width_mm: 100.0,
                    height_mm: 140.0,
                    strokes: strokes.clone(),
                    blocks: vec![3, 3],
                    page_meta: None,
                },
                Options {
                    width_mm: 100.0,
                    pen_mm: 0.35,
                    compensation: Compensation::Off,
                    mode: Mode::Hybrid,
                    dot_dab: false,
                    page: Some(1),
                },
            )
        };
        let proj = &make_book().pages[0];

        // 1. Default GcodeProgress::Off is byte-for-byte identical and emits no markers.
        let mut def_buf = Vec::new();
        let mut off_buf = Vec::new();
        write_gcode(proj, 0.35, &GcodeConfig::default(), &mut def_buf).unwrap();
        write_gcode(
            proj,
            0.35,
            &GcodeConfig {
                progress: GcodeProgress::Off,
                ..GcodeConfig::default()
            },
            &mut off_buf,
        )
        .unwrap();
        assert_eq!(def_buf, off_buf);
        let def_txt = String::from_utf8(def_buf).unwrap();
        assert!(!def_txt.contains("; Stroke "));
        assert!(!def_txt.contains("M73 "));
        assert!(!def_txt.contains("M117 "));

        // 2. GcodeMode::Frame rejects any progress != Off.
        for progress in [
            GcodeProgress::Comments,
            GcodeProgress::M73,
            GcodeProgress::Lcd,
        ] {
            assert!(
                GcodeConfig {
                    mode: GcodeMode::Frame,
                    progress,
                    ..GcodeConfig::default()
                }
                .validate()
                .is_err()
            );
        }

        // 3. Comments mode with merge_gap_mm > 0 emits (chain) suffix, pure ASCII, < 72 chars, no -0.
        let chain_cfg = GcodeConfig {
            merge_gap_mm: 0.3,
            progress: GcodeProgress::Comments,
            ..GcodeConfig::default()
        };
        let mut chain_buf = Vec::new();
        write_gcode(proj, 0.35, &chain_cfg, &mut chain_buf).unwrap();
        let chain_txt = String::from_utf8(chain_buf).unwrap();
        assert!(chain_txt.is_ascii() && chain_txt.lines().all(|l| l.len() < 72));
        assert!(!chain_txt.contains("-0"));
        assert!(chain_txt.contains("; Stroke 1/6\n"), "{chain_txt}");
        assert!(chain_txt.contains("; Stroke 2/6 (chain)\n"), "{chain_txt}");
        assert!(!chain_txt.contains("M73 ") && !chain_txt.contains("M117 "));

        // 4. M73 and Lcd modes across PauseOnColor, KlipperSetServo, and FrameThenPause.
        let check_telemetry = |txt: &str, expect_m117: bool| -> Vec<String> {
            let mut m73: Vec<(u8, u64)> = Vec::new();
            let mut m117: Vec<String> = Vec::new();
            for line in txt.lines() {
                if let Some(rest) = line.strip_prefix("M73 P") {
                    let (p_s, r_s) = rest.split_once(" R").unwrap();
                    let p: u8 = p_s.parse().unwrap();
                    let r: u64 = r_s.parse().unwrap();
                    assert!(p <= 100);
                    if let Some(&(pp, pr)) = m73.last() {
                        assert!(
                            p >= pp && r <= pr,
                            "non-monotonic M73: ({pp},{pr}) -> ({p},{r})"
                        );
                    }
                    m73.push((p, r));
                } else if let Some(msg) = line.strip_prefix("M117 ") {
                    assert!(msg.len() <= 16, "M117 too long ({}): {msg:?}", msg.len());
                    m117.push(msg.to_owned());
                }
            }
            assert!(m73.len() >= 2, "{txt}");
            assert_eq!(m73[0].0, 0);
            assert_eq!(*m73.last().unwrap(), (100, 0));
            assert_eq!(!m117.is_empty(), expect_m117, "{txt}");
            m117
        };

        let m73_cfg = GcodeConfig {
            multi_pen: MultiPenMode::PauseOnColor,
            progress: GcodeProgress::M73,
            ..GcodeConfig::default()
        };
        let mut m73_buf = Vec::new();
        write_gcode(proj, 0.35, &m73_cfg, &mut m73_buf).unwrap();
        let m73_txt = String::from_utf8(m73_buf).unwrap();
        check_telemetry(&m73_txt, false);

        let klipper_lcd_cfg = GcodeConfig {
            lift: PenLift::Servo {
                pen_up_pwm: 30,
                pen_down_pwm: 90,
                dwell_ms: 100,
                dialect: ServoDialect::KlipperSetServo,
                servo_pin: 0,
            },
            mode: GcodeMode::FrameThenPause,
            multi_pen: MultiPenMode::PauseOnColor,
            progress: GcodeProgress::Lcd,
            ..GcodeConfig::default()
        };
        let mut kl_buf = Vec::new();
        write_gcode(proj, 0.35, &klipper_lcd_cfg, &mut kl_buf).unwrap();
        let kl_txt = String::from_utf8(kl_buf).unwrap();
        let kl_msgs = check_telemetry(&kl_txt, true);
        let chk_pos = kl_txt.find("M117 Check frame\n").unwrap();
        let first_pause = kl_txt.find("\nPAUSE\n").unwrap();
        assert!(chk_pos < first_pause);
        assert_eq!(
            kl_txt.matches("M73 P0 R").count(),
            1,
            "FrameThenPause must not duplicate M73 P0:\n{kl_txt}"
        );
        let pen2_lcd = kl_txt.find("M117 Pen2 #c8232d\n").unwrap();
        let swap_pause = kl_txt[first_pause + 1..].find("\nPAUSE\n").unwrap() + first_pause + 1;
        assert!(pen2_lcd < swap_pause, "M117 Pen2 must precede PAUSE");
        assert!(kl_msgs.iter().any(|m| m == "Pen1 #141414"));
        assert_eq!(kl_msgs.last().unwrap(), "Done 6/6");

        // Verify worst-case 16-char LCD budget at MAX_STROKES = 25000.
        assert!("S25000/25000 99%".len() <= 16);
        assert!("Done 25000/25000".len() <= 16);
        assert!("Pen99 #c8232d".len() <= 16);

        // 5. Empty 0-stroke project with Lcd succeeds and emits no progress markers.
        let empty = Project {
            width_mm: 100.0,
            height_mm: 140.0,
            strokes: Vec::new(),
            blocks: Vec::new(),
            page_meta: None,
        };
        let mut empty_buf = Vec::new();
        write_gcode(&empty, 0.35, &klipper_lcd_cfg, &mut empty_buf).unwrap();
        let empty_txt = String::from_utf8(empty_buf).unwrap();
        assert!(
            !empty_txt.contains("; Stroke ")
                && !empty_txt.contains("M73 ")
                && !empty_txt.contains("M117 ")
        );

        // 6. Closed-loop resume parity with Book::slice_page_strokes (SinglePen & PauseOnColor).
        let extract_blocks = |gcode: &str| -> Vec<(usize, usize, Vec<String>)> {
            let mut out = Vec::new();
            let mut cur: Option<(usize, usize, Vec<String>)> = None;
            let mut last_xy: Option<String> = None;
            let mut down = false;
            for line in gcode.lines() {
                if let Some(rest) = line.strip_prefix("; Stroke ") {
                    if rest.starts_with("range: ") {
                        continue;
                    }
                    if let Some(c) = cur.take() {
                        out.push(c);
                    }
                    let head = rest.split_whitespace().next().unwrap();
                    let (id, tot) = head.split_once('/').unwrap();
                    cur = Some((id.parse().unwrap(), tot.parse().unwrap(), Vec::new()));
                    down = false;
                } else if let Some(rest) = line.strip_prefix("G0 X")
                    && rest.contains(" Y")
                {
                    last_xy = Some(
                        rest.split_whitespace()
                            .take(2)
                            .collect::<Vec<_>>()
                            .join(" "),
                    );
                } else if line.starts_with("G1 Z") && line.contains('F') {
                    down = true;
                    if let (Some((_, _, pts)), Some(xy)) = (cur.as_mut(), last_xy.as_ref()) {
                        pts.push(xy.clone());
                    }
                } else if line.starts_with("G0 Z") {
                    down = false;
                } else if let Some(rest) = line.strip_prefix("G1 X")
                    && down
                    && let Some((_, _, pts)) = cur.as_mut()
                {
                    pts.push(
                        rest.split_whitespace()
                            .take(2)
                            .collect::<Vec<_>>()
                            .join(" "),
                    );
                }
            }
            if let Some(c) = cur {
                out.push(c);
            }
            out
        };

        for (color_grouped, multi_pen, start_k) in [
            (false, MultiPenMode::SinglePen, 4usize),
            (true, MultiPenMode::PauseOnColor, 6usize),
        ] {
            let cfg = GcodeConfig {
                multi_pen,
                progress: GcodeProgress::Lcd,
                ..GcodeConfig::default()
            };
            let mut full_buf = Vec::new();
            write_gcode(proj, 0.35, &cfg, &mut full_buf).unwrap();
            let full_txt = String::from_utf8(full_buf).unwrap();
            let full_blocks = extract_blocks(&full_txt);

            let mut sliced = make_book();
            sliced
                .slice_page_strokes(
                    0,
                    StrokeRange {
                        start: start_k,
                        end: None,
                    },
                    color_grouped,
                )
                .unwrap();
            let mut res_buf = Vec::new();
            write_gcode(&sliced.pages[0], 0.35, &cfg, &mut res_buf).unwrap();
            let res_txt = String::from_utf8(res_buf).unwrap();
            let res_blocks = extract_blocks(&res_txt);
            assert_eq!(res_blocks[0].0, start_k);
            assert_eq!(res_blocks[0].1, 6);
            assert_eq!(res_blocks, full_blocks[(start_k - 1)..].to_vec());
            let expected_done = format!("M117 Done {}/6\n", 6 - start_k + 1);
            assert!(res_txt.contains(&expected_done), "{res_txt}");
        }

        // 7. Legacy GcodeConfig JSON without `progress` deserializes to GcodeProgress::Off.
        let legacy: GcodeConfig = serde_json::from_str(r#"{"draw_feed_mm_min":1500}"#).unwrap();
        assert_eq!(legacy.progress, GcodeProgress::Off);

        // 8. Initial M73 R matches estimate_duration_seconds, Pen1 is not immediately overwritten,
        //    and chained `(chain)` strokes defer M117 progress updates.
        let lcd_chain_cfg = GcodeConfig {
            merge_gap_mm: 0.3,
            multi_pen: MultiPenMode::PauseOnColor,
            progress: GcodeProgress::Lcd,
            ..GcodeConfig::default()
        };
        let mut lc_buf = Vec::new();
        write_gcode(proj, 0.35, &lcd_chain_cfg, &mut lc_buf).unwrap();
        let lc_txt = String::from_utf8(lc_buf).unwrap();
        let expected_r =
            (estimate_duration_seconds(proj, &lcd_chain_cfg).max(0.0) / 60.0).ceil() as u64;
        assert!(
            lc_txt.contains(&format!("M73 P0 R{expected_r}\n")),
            "expected M73 P0 R{expected_r}:\n{lc_txt}"
        );
        assert!(
            !lc_txt.contains("M117 S1/6 "),
            "Pen1 LCD message must not be overwritten at k=0:\n{lc_txt}"
        );
        let mut prev_was_chain = false;
        for line in lc_txt.lines() {
            if line.starts_with("; Stroke ") {
                prev_was_chain = line.ends_with("(chain)");
            } else if prev_was_chain {
                assert!(
                    !line.starts_with("M117 S"),
                    "must not emit mid-chain M117 S...: {line}"
                );
                if line.starts_with("G1 X") {
                    prev_was_chain = false;
                }
            }
        }

        // 9. Degenerate <2-pt strokes in SinglePen, PauseOnColor, and FrameThenPause.
        let mixed_strokes = vec![
            mk(vec![[5.0, 5.0]], black, false),
            mk(vec![[10.0, 20.0], [30.0, 20.0]], black, false),
            mk(vec![[12.0, 22.0]], red, false),
            mk(vec![[10.0, 40.0], [30.0, 40.0]], red, false),
        ];
        let mixed_book = || {
            Book::from_test_project(
                Project {
                    width_mm: 100.0,
                    height_mm: 140.0,
                    strokes: mixed_strokes.clone(),
                    blocks: vec![4],
                    page_meta: None,
                },
                Options {
                    width_mm: 100.0,
                    pen_mm: 0.35,
                    compensation: Compensation::Off,
                    mode: Mode::Hybrid,
                    dot_dab: false,
                    page: Some(1),
                },
            )
        };
        let mut sp_deg_buf = Vec::new();
        let sp_deg_cfg = GcodeConfig {
            progress: GcodeProgress::Comments,
            ..GcodeConfig::default()
        };
        write_gcode(&mixed_book().pages[0], 0.35, &sp_deg_cfg, &mut sp_deg_buf).unwrap();
        let sp_deg_txt = String::from_utf8(sp_deg_buf).unwrap();
        assert!(sp_deg_txt.contains("; Stroke 2/4\n") && sp_deg_txt.contains("; Stroke 4/4\n"));
        assert!(!sp_deg_txt.contains("; Stroke 1/4") && !sp_deg_txt.contains("; Stroke 3/4"));

        let mut poc_deg_buf = Vec::new();
        let poc_deg_cfg = GcodeConfig {
            multi_pen: MultiPenMode::PauseOnColor,
            progress: GcodeProgress::Comments,
            ..GcodeConfig::default()
        };
        write_gcode(&mixed_book().pages[0], 0.35, &poc_deg_cfg, &mut poc_deg_buf).unwrap();
        let poc_deg_txt = String::from_utf8(poc_deg_buf).unwrap();
        assert!(poc_deg_txt.contains("; Stroke 1/2\n") && poc_deg_txt.contains("; Stroke 2/2\n"));

        let deg_only = Project {
            width_mm: 100.0,
            height_mm: 140.0,
            strokes: vec![mk(vec![[10.0, 10.0]], black, false)],
            blocks: vec![1],
            page_meta: None,
        };
        let mut do_buf = Vec::new();
        write_gcode(&deg_only, 0.35, &klipper_lcd_cfg, &mut do_buf).unwrap();
        let do_txt = String::from_utf8(do_buf).unwrap();
        assert!(
            !do_txt.contains("; Stroke ") && !do_txt.contains("M73 ") && !do_txt.contains("M117 ")
        );

        // 10. Unbounded caller with total_strokes = 120_000 stays strictly <= 16 chars via fallback.
        let mut huge_meta = super::super::page::blank_meta(100.0, 140.0);
        huge_meta.stroke_range = Some(super::super::StrokeRangeSummary {
            start: 100_001,
            end: 100_002,
            selected_strokes: 2,
            total_strokes: 120_000,
            color_grouped: false,
        });
        let huge_proj = Project {
            width_mm: 100.0,
            height_mm: 140.0,
            strokes: vec![
                mk(vec![[10.0, 20.0], [30.0, 20.0]], black, false),
                mk(vec![[10.0, 40.0], [30.0, 40.0]], black, false),
            ],
            blocks: vec![2],
            page_meta: Some(huge_meta),
        };
        let mut huge_buf = Vec::new();
        write_gcode(
            &huge_proj,
            0.35,
            &GcodeConfig {
                progress: GcodeProgress::Lcd,
                ..GcodeConfig::default()
            },
            &mut huge_buf,
        )
        .unwrap();
        let huge_txt = String::from_utf8(huge_buf).unwrap();
        check_telemetry(&huge_txt, true);
        assert!(huge_txt.contains("M117 S100001 0%\n"), "{huge_txt}");
        assert!(huge_txt.contains("M117 Done 2/120000\n"), "{huge_txt}");
    }
}
