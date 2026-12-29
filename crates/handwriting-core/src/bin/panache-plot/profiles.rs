//! Built-in offline machine profiles for `panache-plot`.
//!
//! Profiles supply curated default machine flags (lift mechanism, PWM/Z heights,
//! feed rates, bed envelope, SVG layer grouping, HP-GL speed/force) without
//! adding external configuration dependencies. Explicit CLI flags always take
//! precedence over profile defaults regardless of flag order.

use crate::{Cli, OutputFormat};
use handwriting_core::writerstudio::{GcodeOrigin, GcodeProgress, ServoDialect, SvgGrouping};

#[derive(Clone, Copy, Debug)]
pub(crate) enum ProfileLift {
    Z {
        pen_up_mm: f64,
        pen_down_mm: f64,
        z_feed_mm_min: f64,
    },
    Servo {
        dialect: ServoDialect,
        pen_up_pwm: f64,
        pen_down_pwm: f64,
        dwell_ms: u16,
        servo_pin: Option<u8>,
    },
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct MachineProfile {
    pub(crate) id: &'static str,
    pub(crate) summary: &'static str,
    pub(crate) format: OutputFormat,
    pub(crate) origin: Option<GcodeOrigin>,
    pub(crate) bed_mm: Option<[f64; 2]>,
    pub(crate) lift: Option<ProfileLift>,
    pub(crate) draw_feed_mm_min: Option<f64>,
    pub(crate) travel_feed_mm_min: Option<f64>,
    pub(crate) accel_mm_s2: Option<f64>,
    pub(crate) pause_on_color: Option<bool>,
    pub(crate) gcode_progress: Option<GcodeProgress>,
    pub(crate) svg_grouping: Option<SvgGrouping>,
    pub(crate) velocity_cm_s: Option<u8>,
    pub(crate) hpgl_force: Option<u8>,
}

const PROFILES: &[MachineProfile] = &[
    MachineProfile {
        id: "writerstudio-z",
        summary: "WriterStudio 三轴 Z 抬笔写字机（GRBL 丝杆/导轨，A4 行程）",
        format: OutputFormat::Gcode,
        origin: Some(GcodeOrigin::BottomLeft),
        bed_mm: Some([210.0, 297.0]),
        lift: Some(ProfileLift::Z {
            pen_up_mm: 3.0,
            pen_down_mm: 0.0,
            z_feed_mm_min: 600.0,
        }),
        draw_feed_mm_min: Some(1800.0),
        travel_feed_mm_min: Some(3600.0),
        accel_mm_s2: Some(500.0),
        pause_on_color: Some(true),
        gcode_progress: None,
        svg_grouping: None,
        velocity_cm_s: None,
        hpgl_force: None,
    },
    MachineProfile {
        id: "eleksdraw-servo",
        summary: "EleksDraw 舵机写字机（GRBL M3 S 脉宽，A4 行程）",
        format: OutputFormat::Gcode,
        origin: Some(GcodeOrigin::BottomLeft),
        bed_mm: Some([210.0, 297.0]),
        lift: Some(ProfileLift::Servo {
            dialect: ServoDialect::GrblM3,
            pen_up_pwm: 30.0,
            pen_down_pwm: 90.0,
            dwell_ms: 140,
            servo_pin: None,
        }),
        draw_feed_mm_min: Some(1500.0),
        travel_feed_mm_min: Some(3000.0),
        accel_mm_s2: Some(400.0),
        pause_on_color: Some(true),
        gcode_progress: None,
        svg_grouping: None,
        velocity_cm_s: None,
        hpgl_force: None,
    },
    MachineProfile {
        id: "idraw-grbl",
        summary: "iDraw / DrawBot 舵机写字机（GRBL M3 高速，A4 行程）",
        format: OutputFormat::Gcode,
        origin: Some(GcodeOrigin::BottomLeft),
        bed_mm: Some([210.0, 297.0]),
        lift: Some(ProfileLift::Servo {
            dialect: ServoDialect::GrblM3,
            pen_up_pwm: 40.0,
            pen_down_pwm: 85.0,
            dwell_ms: 120,
            servo_pin: None,
        }),
        draw_feed_mm_min: Some(2400.0),
        travel_feed_mm_min: Some(4500.0),
        accel_mm_s2: Some(800.0),
        pause_on_color: Some(true),
        gcode_progress: None,
        svg_grouping: None,
        velocity_cm_s: None,
        hpgl_force: None,
    },
    MachineProfile {
        id: "corexy-marlin",
        summary: "CoreXY 改装写字机（Marlin M280 P0，M73 进度，220×220）",
        format: OutputFormat::Gcode,
        origin: Some(GcodeOrigin::BottomLeft),
        bed_mm: Some([220.0, 220.0]),
        lift: Some(ProfileLift::Servo {
            dialect: ServoDialect::MarlinM280,
            pen_up_pwm: 45.0,
            pen_down_pwm: 110.0,
            dwell_ms: 150,
            servo_pin: Some(0),
        }),
        draw_feed_mm_min: Some(1800.0),
        travel_feed_mm_min: Some(4200.0),
        accel_mm_s2: Some(600.0),
        pause_on_color: Some(true),
        gcode_progress: Some(GcodeProgress::M73),
        svg_grouping: None,
        velocity_cm_s: None,
        hpgl_force: None,
    },
    MachineProfile {
        id: "klipper-pen",
        summary: "Klipper 写字笔架（SET_SERVO，M73 进度，220×220）",
        format: OutputFormat::Gcode,
        origin: Some(GcodeOrigin::BottomLeft),
        bed_mm: Some([220.0, 220.0]),
        lift: Some(ProfileLift::Servo {
            dialect: ServoDialect::KlipperSetServo,
            pen_up_pwm: 35.0,
            pen_down_pwm: 95.0,
            dwell_ms: 120,
            servo_pin: None,
        }),
        draw_feed_mm_min: Some(2400.0),
        travel_feed_mm_min: Some(5000.0),
        accel_mm_s2: Some(1000.0),
        pause_on_color: Some(true),
        gcode_progress: Some(GcodeProgress::M73),
        svg_grouping: None,
        velocity_cm_s: None,
        hpgl_force: None,
    },
    MachineProfile {
        id: "axidraw-svg",
        summary: "AxiDraw 兼容 SVG 分层导出（Inkscape layer 图层语义）",
        format: OutputFormat::Svg,
        origin: None,
        bed_mm: None,
        lift: None,
        draw_feed_mm_min: None,
        travel_feed_mm_min: None,
        accel_mm_s2: None,
        pause_on_color: None,
        gcode_progress: None,
        svg_grouping: Some(SvgGrouping::Axidraw),
        velocity_cm_s: None,
        hpgl_force: None,
    },
    MachineProfile {
        id: "hp7475a",
        summary: "HP 7475A 经典笔式绘图仪（HP-GL，VS20 FS3，297×215）",
        format: OutputFormat::Hpgl,
        origin: Some(GcodeOrigin::BottomLeft),
        bed_mm: Some([297.0, 215.0]),
        lift: None,
        draw_feed_mm_min: None,
        travel_feed_mm_min: None,
        accel_mm_s2: None,
        pause_on_color: None,
        gcode_progress: None,
        svg_grouping: None,
        velocity_cm_s: Some(20),
        hpgl_force: Some(3),
    },
];

/// Normalizes ASCII case and treats `_` equivalently to `-` for profile lookup.
pub(crate) fn resolve_profile(raw: &str) -> Option<&'static MachineProfile> {
    let normalized: String = raw
        .trim()
        .chars()
        .map(|c| {
            if c == '_' {
                '-'
            } else {
                c.to_ascii_lowercase()
            }
        })
        .collect();
    PROFILES.iter().find(|p| p.id == normalized)
}

fn format_name(fmt: OutputFormat) -> &'static str {
    match fmt {
        OutputFormat::Json => "json",
        OutputFormat::Gcode => "gcode",
        OutputFormat::FrameGcode => "frame-gcode",
        OutputFormat::FramePauseGcode => "frame-pause-gcode",
        OutputFormat::Hpgl => "hpgl",
        OutputFormat::FrameHpgl => "frame-hpgl",
        OutputFormat::Svg => "svg",
        OutputFormat::Dxf => "dxf",
        OutputFormat::Wsproj => "wsproj",
        OutputFormat::Html => "html",
    }
}

fn origin_name(origin: GcodeOrigin) -> &'static str {
    match origin {
        GcodeOrigin::BottomLeft => "bottom-left",
        GcodeOrigin::TopLeft => "top-left",
    }
}

fn dialect_name(d: ServoDialect) -> &'static str {
    match d {
        ServoDialect::GrblM3 => "grbl-m3",
        ServoDialect::LaserM3M5 => "laser-m3-m5",
        ServoDialect::MarlinM280 => "marlin-m280",
        ServoDialect::KlipperSetServo => "klipper-set-servo",
        ServoDialect::GrblHalM68 => "grblhal-m68",
    }
}

fn progress_name(p: GcodeProgress) -> &'static str {
    match p {
        GcodeProgress::Off => "off",
        GcodeProgress::Comments => "comments",
        GcodeProgress::M73 => "m73",
        GcodeProgress::Lcd => "lcd",
    }
}

fn svg_grouping_name(g: SvgGrouping) -> &'static str {
    match g {
        SvgGrouping::Blocks => "blocks",
        SvgGrouping::ByColor => "by-color",
        SvgGrouping::ByKind => "by-kind",
        SvgGrouping::Axidraw => "axidraw",
        SvgGrouping::Preview => "preview",
    }
}

fn lift_label(lift: Option<ProfileLift>) -> String {
    match lift {
        None => "-".to_owned(),
        Some(ProfileLift::Z {
            pen_up_mm,
            pen_down_mm,
            z_feed_mm_min,
        }) => format!("z({pen_up_mm}/{pen_down_mm}mm @{z_feed_mm_min:.0})"),
        Some(ProfileLift::Servo {
            dialect,
            pen_up_pwm,
            pen_down_pwm,
            dwell_ms,
            ..
        }) => format!(
            "servo({} {pen_up_pwm:.0}/{pen_down_pwm:.0} {dwell_ms}ms)",
            dialect_name(dialect)
        ),
    }
}

/// Applies profile defaults strictly to flags that the user did not set explicitly.
///
/// Format-specific parameters are only filled when the effective output format
/// accepts them, and lift-specific parameters are only filled when the effective
/// lift mechanism matches the profile's lift mode, so overriding `--format svg`
/// or `--lift z` never trips cross-mode validation errors.
pub(crate) fn apply_profile(cli: &mut Cli, profile: &'static MachineProfile) {
    cli.resolved_profile = Some(profile.id);
    if !cli.format_set {
        cli.format = profile.format;
    }

    let is_gcode = matches!(
        cli.format,
        OutputFormat::Gcode | OutputFormat::FrameGcode | OutputFormat::FramePauseGcode
    );
    let is_hpgl = matches!(cli.format, OutputFormat::Hpgl | OutputFormat::FrameHpgl);
    let is_dxf = cli.format == OutputFormat::Dxf;
    let is_html = cli.format == OutputFormat::Html;
    let is_machine = is_gcode || is_hpgl;

    if (is_machine || is_dxf)
        && !cli.origin_set
        && let Some(origin) = profile.origin
    {
        cli.origin = origin;
    }
    if (is_machine || is_html || is_dxf) && cli.bed_mm.is_none() {
        cli.bed_mm = profile.bed_mm;
    }

    if is_gcode || is_html {
        if let Some(lift) = profile.lift {
            let profile_is_servo = matches!(lift, ProfileLift::Servo { .. });
            let has_z_only_flags =
                cli.z_feed.is_some() || cli.z_pressure_mm.is_some() || cli.taper_mm.is_some();
            let has_servo_only_flags =
                cli.servo_dialect_set || cli.servo_dwell_ms.is_some() || cli.servo_pin.is_some();
            if !cli.lift_set {
                if is_html && profile_is_servo && has_z_only_flags {
                    cli.servo_lift = false;
                } else if is_html && !profile_is_servo && has_servo_only_flags {
                    cli.servo_lift = true;
                } else {
                    cli.servo_lift = profile_is_servo;
                }
            }
            if cli.servo_lift == profile_is_servo {
                match lift {
                    ProfileLift::Z {
                        pen_up_mm,
                        pen_down_mm,
                        z_feed_mm_min,
                    } => {
                        if cli.pen_up.is_none() {
                            cli.pen_up = Some(pen_up_mm);
                        }
                        if cli.pen_down.is_none() {
                            cli.pen_down = Some(pen_down_mm);
                        }
                        if cli.z_feed.is_none() {
                            cli.z_feed = Some(z_feed_mm_min);
                        }
                    }
                    ProfileLift::Servo {
                        dialect,
                        pen_up_pwm,
                        pen_down_pwm,
                        dwell_ms,
                        servo_pin,
                    } => {
                        if !cli.servo_dialect_set {
                            cli.servo_dialect = dialect;
                        }
                        if !cli.servo_dialect_set || cli.servo_dialect == dialect {
                            if cli.pen_up.is_none() {
                                cli.pen_up = Some(pen_up_pwm);
                            }
                            if cli.pen_down.is_none() {
                                cli.pen_down = Some(pen_down_pwm);
                            }
                        }
                        if cli.servo_dwell_ms.is_none() {
                            cli.servo_dwell_ms = Some(dwell_ms);
                        }
                        if cli.servo_pin.is_none() {
                            cli.servo_pin = servo_pin;
                        }
                    }
                }
            }
        }
        if cli.draw_feed.is_none() {
            cli.draw_feed = profile.draw_feed_mm_min;
        }
        if cli.travel_feed.is_none() {
            cli.travel_feed = profile.travel_feed_mm_min;
        }
        if cli.accel.is_none() {
            cli.accel = profile.accel_mm_s2;
        }
        if !cli.pause_on_color_set
            && let Some(pause) = profile.pause_on_color
        {
            cli.pause_on_color = pause;
        }
        if is_gcode
            && !cli.gcode_progress_set
            && matches!(
                cli.format,
                OutputFormat::Gcode | OutputFormat::FramePauseGcode
            )
            && let Some(progress) = profile.gcode_progress
        {
            cli.gcode_progress = progress;
        }
    }

    if cli.format == OutputFormat::Svg
        && !cli.svg_grouping_set
        && let Some(grouping) = profile.svg_grouping
    {
        cli.svg_grouping = grouping;
    }

    if is_hpgl {
        if cli.velocity_cm_s.is_none() {
            cli.velocity_cm_s = profile.velocity_cm_s;
        }
        if cli.hpgl_force.is_none() {
            cli.hpgl_force = profile.hpgl_force;
        }
    }
}

pub(crate) fn format_profiles_table() -> String {
    let mut out = String::new();
    for p in PROFILES {
        let bed = p
            .bed_mm
            .map_or_else(|| "-".to_owned(), |[w, h]| format!("{w:.0}x{h:.0}mm"));
        out.push_str(&format!(
            "{}\t{}\t{}\t{}\t{}\n",
            p.id,
            format_name(p.format),
            lift_label(p.lift),
            bed,
            p.summary
        ));
    }
    out
}

pub(crate) fn profiles_json() -> serde_json::Value {
    let items: Vec<serde_json::Value> = PROFILES
        .iter()
        .map(|p| {
            let mut obj = serde_json::json!({
                "id": p.id,
                "format": format_name(p.format),
                "summary": p.summary,
            });
            if let Some(origin) = p.origin {
                obj["origin"] = serde_json::json!(origin_name(origin));
            }
            if let Some([w, h]) = p.bed_mm {
                obj["bed_mm"] = serde_json::json!([w, h]);
            }
            match p.lift {
                Some(ProfileLift::Z {
                    pen_up_mm,
                    pen_down_mm,
                    z_feed_mm_min,
                }) => {
                    obj["lift"] = serde_json::json!("z");
                    obj["pen_up"] = serde_json::json!(pen_up_mm);
                    obj["pen_down"] = serde_json::json!(pen_down_mm);
                    obj["z_feed"] = serde_json::json!(z_feed_mm_min);
                }
                Some(ProfileLift::Servo {
                    dialect,
                    pen_up_pwm,
                    pen_down_pwm,
                    dwell_ms,
                    servo_pin,
                }) => {
                    obj["lift"] = serde_json::json!("servo");
                    obj["servo_dialect"] = serde_json::json!(dialect_name(dialect));
                    obj["pen_up"] = serde_json::json!(pen_up_pwm);
                    obj["pen_down"] = serde_json::json!(pen_down_pwm);
                    obj["servo_dwell_ms"] = serde_json::json!(dwell_ms);
                    if let Some(pin) = servo_pin {
                        obj["servo_pin"] = serde_json::json!(pin);
                    }
                }
                None => {}
            }
            if let Some(f) = p.draw_feed_mm_min {
                obj["draw_feed"] = serde_json::json!(f);
            }
            if let Some(f) = p.travel_feed_mm_min {
                obj["travel_feed"] = serde_json::json!(f);
            }
            if let Some(a) = p.accel_mm_s2 {
                obj["accel"] = serde_json::json!(a);
            }
            if let Some(pause) = p.pause_on_color {
                obj["pause_on_color"] = serde_json::json!(pause);
            }
            if let Some(progress) = p.gcode_progress {
                obj["gcode_progress"] = serde_json::json!(progress_name(progress));
            }
            if let Some(grouping) = p.svg_grouping {
                obj["svg_grouping"] = serde_json::json!(svg_grouping_name(grouping));
            }
            if let Some(v) = p.velocity_cm_s {
                obj["velocity_cm_s"] = serde_json::json!(v);
            }
            if let Some(f) = p.hpgl_force {
                obj["hpgl_force"] = serde_json::json!(f);
            }
            obj
        })
        .collect();
    serde_json::json!({
        "format": "panache-plot-profiles",
        "version": 1,
        "profiles": items,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse_args;

    #[test]
    fn resolve_profile_normalizes_case_and_underscores() {
        assert_eq!(PROFILES.len(), 7);
        assert_eq!(
            resolve_profile("WRITERSTUDIO_Z").unwrap().id,
            "writerstudio-z"
        );
        assert_eq!(
            resolve_profile(" EleksDraw-Servo ").unwrap().id,
            "eleksdraw-servo"
        );
        assert_eq!(resolve_profile("hp7475a").unwrap().id, "hp7475a");
        assert!(resolve_profile("unknown-bot").is_none());
    }

    #[test]
    fn explicit_flags_always_win_regardless_of_order() {
        let before = parse_args(
            [
                "--calibration",
                "--draw-feed",
                "999",
                "--pen-up",
                "55",
                "--bed-mm",
                "300,300",
                "--profile",
                "eleksdraw_servo",
            ]
            .into_iter()
            .map(str::to_owned),
        )
        .unwrap();
        let after = parse_args(
            [
                "--calibration",
                "--profile",
                "eleksdraw-servo",
                "--draw-feed",
                "999",
                "--pen-up",
                "55",
                "--bed-mm",
                "300,300",
            ]
            .into_iter()
            .map(str::to_owned),
        )
        .unwrap();
        for cli in [&before, &after] {
            assert_eq!(cli.resolved_profile, Some("eleksdraw-servo"));
            assert_eq!(cli.format, OutputFormat::Gcode);
            assert!(cli.servo_lift);
            assert_eq!(cli.servo_dialect, ServoDialect::GrblM3);
            assert_eq!(cli.pen_up, Some(55.0));
            assert_eq!(cli.pen_down, Some(90.0));
            assert_eq!(cli.servo_dwell_ms, Some(140));
            assert_eq!(cli.draw_feed, Some(999.0));
            assert_eq!(cli.travel_feed, Some(3000.0));
            assert_eq!(cli.accel, Some(400.0));
            assert_eq!(cli.bed_mm, Some([300.0, 300.0]));
            assert!(cli.pause_on_color);
        }
    }

    #[test]
    fn cross_mode_overrides_avoid_incompatible_profile_defaults() {
        let z_override = parse_args(
            [
                "--calibration",
                "--profile",
                "eleksdraw-servo",
                "--lift",
                "z",
            ]
            .into_iter()
            .map(str::to_owned),
        )
        .unwrap();
        assert!(!z_override.servo_lift);
        assert!(z_override.servo_dwell_ms.is_none());
        assert!(!z_override.servo_dialect_set);
        assert!(z_override.pen_up.is_none());

        let svg_override = parse_args(
            [
                "--calibration",
                "--profile",
                "corexy-marlin",
                "--format",
                "svg",
            ]
            .into_iter()
            .map(str::to_owned),
        )
        .unwrap();
        assert_eq!(svg_override.format, OutputFormat::Svg);
        assert_eq!(svg_override.gcode_progress, GcodeProgress::Off);
        assert!(svg_override.bed_mm.is_none());

        let frame_override = parse_args(
            [
                "--calibration",
                "--profile",
                "klipper-pen",
                "--format",
                "frame-gcode",
            ]
            .into_iter()
            .map(str::to_owned),
        )
        .unwrap();
        assert_eq!(frame_override.format, OutputFormat::FrameGcode);
        assert_eq!(frame_override.gcode_progress, GcodeProgress::Off);

        let no_pause_before = parse_args(
            [
                "--calibration",
                "--no-pause-on-color",
                "--profile",
                "eleksdraw-servo",
            ]
            .into_iter()
            .map(str::to_owned),
        )
        .unwrap();
        let no_pause_after = parse_args(
            [
                "--calibration",
                "--profile",
                "eleksdraw-servo",
                "--no-pause-on-color",
            ]
            .into_iter()
            .map(str::to_owned),
        )
        .unwrap();
        assert!(!no_pause_before.pause_on_color);
        assert!(!no_pause_after.pause_on_color);

        let dialect_override = parse_args(
            [
                "--calibration",
                "--profile",
                "corexy-marlin",
                "--servo-dialect",
                "grblhal-m68",
            ]
            .into_iter()
            .map(str::to_owned),
        )
        .unwrap();
        assert_eq!(dialect_override.servo_dialect, ServoDialect::GrblHalM68);
        assert!(dialect_override.pen_up.is_none());
        assert!(dialect_override.pen_down.is_none());
    }

    #[test]
    fn all_seven_profiles_pass_validation_for_calibration_and_emit_json() {
        for p in PROFILES {
            let cli = parse_args(
                ["--calibration", "--profile", p.id]
                    .into_iter()
                    .map(str::to_owned),
            )
            .unwrap();
            assert_eq!(cli.resolved_profile, Some(p.id));
        }
        let doc = profiles_json();
        assert_eq!(doc["format"], "panache-plot-profiles");
        assert_eq!(doc["version"], 1);
        assert_eq!(doc["profiles"].as_array().unwrap().len(), 7);
        let table = format_profiles_table();
        for p in PROFILES {
            assert!(table.contains(p.id));
        }
    }
}
