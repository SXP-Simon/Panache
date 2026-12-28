//! Export one STEM homework page into a complete set of offline plotter deliverables
//! (`.png`, `.wsproj`, `1:1 mm .svg`, `.plotter.json`, Z-axis & SG90 servo `.gcode`)
//! for DIY CoreXY / SCARA / GRBL pen-plotter developers.
#[path = "support/diagram_fonts.rs"]
mod diagram_fonts;

use handwriting_core::{
    Cancellation, Limits, Parameters, RenderRequest, export,
    fonts::LatinFont,
    render,
    writerstudio::{self, Compensation, GcodeConfig, GcodeOrigin, Mode, Options, PenLift},
};
use std::{env, fs, path::PathBuf};

const STEM_HOMEWORK: &str = r#"物理实验：伏安法测电阻  Lab 01
由欧姆定律 R = (U)/(I)，代入 U = 2.0 V、I = 0.20 A 得 R = 10.0 Ω。
误差斜边估算：s = √((ΔU)² + (ΔI)²)
\begin{circuitikz}
\draw (0,0) to[V,l=$E$] (0,3) to[ammeter,l=$A$] (4.5,3) to[R,l=$R$] (4.5,0) -- (0,0);
\draw (1.2,3) -- (1.2,4.2) to[voltmeter,l=$V$] (3.3,4.2) -- (3.3,3);
\end{circuitikz}
⟦ ── ; | 电压 U (V) | 电流 I (A) | 电阻 R (Ω) | ; ── ; | 1.0 | 0.10 | 10.0 | ; ╌╌ ; | 2.0 | 0.20 | 10.0 | ; ── ⟧"#;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir = PathBuf::from(env::args().nth(1).ok_or("usage: diy_plotter_kit NEW_DIR")?);
    fs::create_dir_all(&dir)?;
    let request = RenderRequest {
        text: STEM_HOMEWORK.into(),
        fonts: diagram_fonts::for_text("李国夫手写体.ttf", STEM_HOMEWORK)?,
        background: None,
        extra_backgrounds: vec![],
        limits: Limits::default(),
        params: Parameters {
            width: Some(1480),
            height: Some(2100),
            font_size: 58.,
            line_spacing: 102.,
            left_margin: 135.,
            right_margin: 115.,
            top_margin: 130.,
            bottom_margin: 90.,
            strikethrough_probability: 0.,
            perturb_theta_sigma: 0.02,
            font_size_sigma: 1.,
            hand_drawn_tables: true,
            math_pen_dynamics: true,
            latin_font: Some(LatinFont::Kalam),
            latin_digits: true,
            latin_font_scale: 95,
            preview: false,
            transparent_background: true,
            seed: 42,
            ..Parameters::default()
        },
    };
    let cancel = Cancellation::default();
    render(&request, &cancel, |i, im| {
        if i == 0 {
            fs::write(dir.join("homework.png"), export::png(&im)?)
                .map_err(|e| handwriting_core::Error::new("storage_failed", e.to_string()))?;
        }
        Ok(())
    })?;

    let opts = Options {
        width_mm: 148.,
        pen_mm: 0.35,
        compensation: Compensation::Light,
        mode: Mode::Hybrid,
        dot_dab: false,
        page: Some(1),
    };
    let book = writerstudio::generate(&request, opts, &cancel, |_| Ok(()))?;
    let page = &book.pages()[0];

    book.write(fs::File::create(dir.join("homework.wsproj"))?, &cancel)?;
    book.write_svg(0, fs::File::create(dir.join("homework-p1.svg"))?, &cancel)?;
    let json_path = dir.join("homework.plotter.json");
    book.write_plotter_json(fs::File::create(&json_path)?, &cancel)?;

    let z_cfg = GcodeConfig {
        lift: PenLift::ZAxis {
            pen_up_mm: 3.0,
            pen_down_mm: 0.0,
            z_feed_mm_min: 600.0,
            z_pressure_mm: 0.45,
            taper_mm: 1.2,
        },
        origin: GcodeOrigin::BottomLeft,
        draw_feed_mm_min: 1800.0,
        travel_feed_mm_min: None,
        corner_slowdown: true,
        merge_gap_mm: 0.18,
        ..GcodeConfig::default()
    };
    book.write_gcode(
        0,
        &z_cfg,
        fs::File::create(dir.join("homework-p1-z.gcode"))?,
        &cancel,
    )?;

    let servo_cfg = GcodeConfig {
        lift: PenLift::Servo {
            pen_up_pwm: 35,
            pen_down_pwm: 95,
            dwell_ms: 120,
            dialect: writerstudio::ServoDialect::GrblM3,
            servo_pin: 0,
        },
        origin: GcodeOrigin::BottomLeft,
        draw_feed_mm_min: 1800.0,
        travel_feed_mm_min: None,
        corner_slowdown: true,
        merge_gap_mm: 0.18,
        ..GcodeConfig::default()
    };
    book.write_gcode(
        0,
        &servo_cfg,
        fs::File::create(dir.join("homework-p1-servo.gcode"))?,
        &cancel,
    )?;

    book.write_hpgl(
        0,
        &writerstudio::HpglConfig {
            velocity_cm_s: Some(18),
            merge_gap_mm: 0.18,
            ..Default::default()
        },
        fs::File::create(dir.join("homework-p1.hpgl"))?,
        &cancel,
    )?;

    let payload: serde_json::Value = serde_json::from_slice(&fs::read(&json_path)?)?;
    let (mut p_min, mut p_max) = (1.0_f64, 0.0_f64);
    if let Some(blocks) = payload["pages"][0]["blocks"].as_array() {
        for blk in blocks {
            for s in blk["strokes"].as_array().into_iter().flatten() {
                for v in s["pressure"].as_array().into_iter().flatten() {
                    if let Some(p) = v.as_f64() {
                        p_min = p_min.min(p);
                        p_max = p_max.max(p);
                    }
                }
            }
        }
    }

    println!("Panache DIY plotter kit generated at {}", dir.display());
    println!(
        "  sheet: {:.1} x {:.1} mm | blocks: {} | strokes: {} (native {}, extra {})",
        page.width_mm,
        page.height_mm,
        page.object_count(),
        page.stroke_count(),
        page.native_strokes(),
        page.extra_strokes()
    );
    println!(
        "  travel: pen_down={:.2} mm | air={:.2} mm | pressure=[{:.3}, {:.3}]",
        page.travel_mm(),
        page.air_travel_mm(),
        p_min,
        p_max
    );
    println!("  outputs:");
    println!("    homework.png             透明背景参考稿");
    println!("    homework.wsproj          WriterStudio v1 工程（不含 pressure 字段）");
    println!("    homework-p1.svg          1:1 物理毫米单线 SVG");
    println!("    homework.plotter.json    开放轨迹 JSON（左上原点 mm + 横线参考 + 压感）");
    println!("    homework-p1-z.gcode      GRBL 1.1 Z 轴弹簧笔 G-code（含起收笔渐入渐出）");
    println!("    homework-p1-servo.gcode  GRBL 1.1 SG90 舵机 PWM G-code（M3 S.. + G4 P..）");
    println!("    homework-p1.hpgl         经典 HP-GL（40 整数单位/mm，VS18，SP1..SP8）");
    println!("  integration tips:");
    println!(
        "    - CoreXY / Cartesian: 直接使用 homework-p1-z.gcode 或 homework-p1-servo.gcode；正式落笔前先抬笔空程核对原点与行程。"
    );
    println!(
        "    - 2-link SCARA: 读取 homework.plotter.json 的 pages[i].blocks[*].strokes[*].pts（左上原点 mm），经逆运动学解算 (theta1, theta2)，并使用 pressure[k] 映射舵机/音圈压感。"
    );
    Ok(())
}
