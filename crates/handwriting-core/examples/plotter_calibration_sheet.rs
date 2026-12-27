//! Generate an offline 4-block hardware calibration sheet in all 5 Panache plotter formats
//! (`.wsproj`, `.svg`, `.plotter.json`, `.gcode` with `dot_dwell_ms=80`, and `.hpgl`).
use handwriting_core::writerstudio::{
    CalibrationSpec, GcodeConfig, HpglConfig, calibration_project,
};
use std::{env, fs, path::PathBuf};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir = PathBuf::from(
        env::args()
            .nth(1)
            .ok_or("usage: plotter_calibration_sheet NEW_DIR [WIDTH_MM] [HEIGHT_MM] [PEN_MM]")?,
    );
    let parse = |idx: usize, fallback: f64| -> Result<f64, Box<dyn std::error::Error>> {
        match env::args().nth(idx) {
            Some(v) => Ok(v.parse::<f64>()?),
            None => Ok(fallback),
        }
    };
    let spec = CalibrationSpec {
        width_mm: parse(2, 148.0)?,
        height_mm: parse(3, 210.0)?,
        pen_mm: parse(4, 0.35)?,
    };
    fs::create_dir_all(&dir)?;
    let proj = calibration_project(spec)?;

    proj.write(fs::File::create(dir.join("calibration.wsproj"))?)?;
    proj.write_svg(spec.pen_mm, fs::File::create(dir.join("calibration.svg"))?)?;
    proj.write_plotter_json(
        spec.pen_mm,
        fs::File::create(dir.join("calibration.plotter.json"))?,
    )?;
    let gcode_cfg = GcodeConfig {
        dot_dwell_ms: 80,
        ..GcodeConfig::default()
    };
    proj.write_gcode(
        spec.pen_mm,
        &gcode_cfg,
        fs::File::create(dir.join("calibration-z.gcode"))?,
    )?;
    proj.write_hpgl(
        &HpglConfig {
            velocity_cm_s: Some(15),
            bed_mm: Some([spec.width_mm + 10.0, spec.height_mm + 10.0]),
            ..HpglConfig::default()
        },
        fs::File::create(dir.join("calibration.hpgl"))?,
    )?;

    println!(
        "Panache plotter calibration sheet generated at {}",
        dir.display()
    );
    println!(
        "  sheet: {:.1} x {:.1} mm | pen: {:.2} mm | blocks: {} | strokes: {} (all native)",
        proj.width_mm,
        proj.height_mm,
        spec.pen_mm,
        proj.object_count(),
        proj.stroke_count()
    );
    println!(
        "  travel: pen_down={:.2} mm | air={:.2} mm | est_time={:.1}s",
        proj.travel_mm(),
        proj.air_travel_mm(),
        proj.estimate_duration_seconds(&gcode_cfg)
    );
    println!("  outputs:");
    println!("    calibration.wsproj        WriterStudio v1 4-block calibration project");
    println!("    calibration.svg           1:1 mm SVG (top-left origin)");
    println!("    calibration.plotter.json  panache-plotter v1 JSON");
    println!("    calibration-z.gcode       GRBL 1.1 Z-axis G-code (dot_dwell_ms=80)");
    println!("    calibration.hpgl          Classic HP-GL (40 units/mm, VS15, SP1)");
    Ok(())
}
