//! Panache multi-pen & 2-link SCARA kinematics demonstration.
//!
//! Renders an A5 STEM homework sheet with dark-ink solutions and red (`#c8232d`)
//! `fine_edits` annotations, exports:
//!   - `homework-multipen.svg`     AxiDraw/`vpype` `<g inkscape:groupmode="layer">` SVG
//!   - `homework-multipen.gcode`   Offline GRBL G-code with `PauseOnColor` (`M0` pen swap)
//!   - `homework-raw.plotter.json` Unsubdivided trajectory JSON
//!   - `homework-scara.plotter.json` Uniform arc-length subdivided JSON (`max_segment_mm = 0.8`)
//!   - `scara-metrics.json`        2-link SCARA (`L1=L2=150 mm`) joint-space chord-error summary
//!
//! Usage:
//!   cargo run --locked -p handwriting-core --example scara_multipen_demo -- /tmp/panache-scara-demo
use handwriting_core::{
    Cancellation, FontBook, Limits, Parameters, RenderRequest,
    fine_edit::{self, Adjustment, Adjustments},
    writerstudio::{self, Compensation, GcodeConfig, Mode, MultiPenMode, Options, SvgGrouping},
};
use serde_json::Value;
use std::{fs, path::PathBuf};

const L1: f64 = 150.0;
const L2: f64 = 150.0;
// Offset A5 sheet (148 x 210 mm) into the clean annular workspace of a 2-link SCARA.
const ROBOT_OFFSET: [f64; 2] = [75.0, -105.0];

fn scara_ik([x, y]: [f64; 2]) -> (f64, f64) {
    let r2 = x * x + y * y;
    let cos_t2 = ((r2 - L1 * L1 - L2 * L2) / (2.0 * L1 * L2)).clamp(-1.0, 1.0);
    let t2 = cos_t2.acos(); // elbow-down branch
    let t1 = y.atan2(x) - (L2 * t2.sin()).atan2(L1 + L2 * cos_t2);
    (t1, t2)
}

fn scara_fk(t1: f64, t2: f64) -> [f64; 2] {
    [
        L1 * t1.cos() + L2 * (t1 + t2).cos(),
        L1 * t1.sin() + L2 * (t1 + t2).sin(),
    ]
}

fn max_chord_error_mm(json_bytes: &[u8]) -> (f64, f64, [f64; 2], [f64; 2], usize) {
    let doc: Value = serde_json::from_slice(json_bytes).expect("valid plotter json");
    let mut worst_err = 0.0_f64;
    let mut worst_seg = 0.0_f64;
    let mut worst_a = [0.0, 0.0];
    let mut worst_b = [0.0, 0.0];
    let mut vertices = 0usize;
    for blk in doc["pages"][0]["blocks"].as_array().unwrap() {
        for s in blk["strokes"].as_array().unwrap() {
            let pts = s["pts"].as_array().unwrap();
            vertices += pts.len();
            for w in pts.windows(2) {
                let a = [
                    w[0][0].as_f64().unwrap() + ROBOT_OFFSET[0],
                    w[0][1].as_f64().unwrap() + ROBOT_OFFSET[1],
                ];
                let b = [
                    w[1][0].as_f64().unwrap() + ROBOT_OFFSET[0],
                    w[1][1].as_f64().unwrap() + ROBOT_OFFSET[1],
                ];
                let seg_len = (b[0] - a[0]).hypot(b[1] - a[1]);
                let (t1a, t2a) = scara_ik(a);
                let (t1b, t2b) = scara_ik(b);
                // Midpoint error between straight Cartesian line and joint-linear motion.
                let cart_mid = [0.5 * (a[0] + b[0]), 0.5 * (a[1] + b[1])];
                let joint_mid = scara_fk(0.5 * (t1a + t1b), 0.5 * (t2a + t2b));
                let err = (joint_mid[0] - cart_mid[0]).hypot(joint_mid[1] - cart_mid[1]);
                if err > worst_err {
                    worst_err = err;
                    worst_seg = seg_len;
                    worst_a = a;
                    worst_b = b;
                }
            }
        }
    }
    (worst_err, worst_seg, worst_a, worst_b, vertices)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir = std::env::args()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/tmp/panache-scara-demo"));
    fs::create_dir_all(&dir)?;

    let primary = fs::read(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/font_assets/李国夫手写体.ttf"),
    )?;
    let fallback = fs::read(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/font_assets/霞鹜文楷.ttf"),
    )?;
    let text = "实验记录：伏安法\n解：R = U / I = 10.0 Ω\n批改：表头完整，单位正确！\n\n⟦ 测量次数 | 电压 U(V) | 电流 I(A) | 电阻 R(Ω) ; ── ; 1 | 2.00 | 0.20 | 10.0 ; 2 | 4.00 | 0.40 | 10.0 ⟧";

    let mut req = RenderRequest {
        text: text.into(),
        fonts: FontBook::new(&primary, &[fallback])?,
        params: Parameters {
            width: Some(1480),
            height: Some(2100),
            font_size: 46.0,
            line_spacing: 86.0,
            left_margin: 90.0,
            top_margin: 120.0,
            right_margin: 90.0,
            bottom_margin: 100.0,
            seed: 42,
            preview: false,
            fill: [20, 32, 48, 255],
            font_size_sigma: 0.0,
            strikethrough_probability: 0.0,
            hand_drawn_tables: false,
            ink_layers: true,
            fine_edit: true,
            ..Parameters::default()
        },
        limits: Limits::default(),
        background: None,
        extra_backgrounds: vec![],
    };

    let cancel = Cancellation::default();
    let (key, boxes) = fine_edit::inspect_page(&req, 1, &cancel)?;
    // Color the third line ("批改：...") and table frame red (#c8232d) to simulate teacher markup.
    let red = |id: u32| -> Adjustment {
        serde_json::from_value(serde_json::json!({
            "id": id,
            "dx": 0,
            "dy": 0,
            "scale": 100,
            "angle": 0,
            "opacity": 100,
            "color": [200, 35, 45]
        }))
        .unwrap()
    };
    let mut edits = Vec::new();
    for b in &boxes {
        if b.is_grid_table || b.bounds[1] > 260 && b.bounds[1] < 365 {
            edits.push(red(b.id));
        }
    }
    req.params.fine_edits = Some(Adjustments { key, glyphs: edits });

    let options = Options {
        width_mm: 148.0,
        pen_mm: 0.35,
        compensation: Compensation::Off,
        mode: Mode::Hybrid,
        dot_dab: false,
        page: Some(1),
    };
    let book = writerstudio::generate(&req, options, &cancel, |_| Ok(()))?;

    let svg_path = dir.join("homework-multipen.svg");
    book.write_svg_with_grouping(
        0,
        SvgGrouping::ByColor,
        fs::File::create(&svg_path)?,
        &cancel,
    )?;

    let gcode_cfg = GcodeConfig {
        multi_pen: MultiPenMode::PauseOnColor,
        ..GcodeConfig::default()
    };
    let gcode_path = dir.join("homework-multipen.gcode");
    book.write_gcode(0, &gcode_cfg, fs::File::create(&gcode_path)?, &cancel)?;

    let mut raw_json = Vec::new();
    book.write_plotter_json_with_max_segment(None, &mut raw_json, &cancel)?;
    fs::write(dir.join("homework-raw.plotter.json"), &raw_json)?;

    let mut scara_json = Vec::new();
    book.write_plotter_json_with_max_segment(Some(0.8), &mut scara_json, &cancel)?;
    fs::write(dir.join("homework-scara.plotter.json"), &scara_json)?;

    let (raw_err, raw_seg, raw_a, raw_b, raw_verts) = max_chord_error_mm(&raw_json);
    let (sub_err, sub_seg, _, _, sub_verts) = max_chord_error_mm(&scara_json);

    let gcode_text = fs::read_to_string(&gcode_path)?;
    let m0_count = gcode_text.lines().filter(|&l| l == "M0").count();
    let max_line_len = gcode_text.lines().map(str::len).max().unwrap_or(0);

    let metrics = serde_json::json!({
        "l1_mm": L1,
        "l2_mm": L2,
        "robot_offset_mm": ROBOT_OFFSET,
        "raw_vertices": raw_verts,
        "subdivided_vertices": sub_verts,
        "raw_max_segment_mm": (raw_seg * 1000.0).round() / 1000.0,
        "subdivided_max_segment_mm": (sub_seg * 1000.0).round() / 1000.0,
        "raw_max_chord_error_mm": (raw_err * 10000.0).round() / 10000.0,
        "subdivided_max_chord_error_mm": (sub_err * 10000.0).round() / 10000.0,
        "worst_segment_a": raw_a,
        "worst_segment_b": raw_b,
        "m0_pen_swaps": m0_count,
        "gcode_max_line_len": max_line_len,
    });
    fs::write(
        dir.join("scara-metrics.json"),
        serde_json::to_string_pretty(&metrics)?,
    )?;

    println!("SCARA multi-pen demo generated at {}", dir.display());
    println!("  raw vertices={raw_verts} (worst seg={raw_seg:.2} mm, chord error={raw_err:.4} mm)");
    println!("  sub vertices={sub_verts} (worst seg={sub_seg:.2} mm, chord error={sub_err:.4} mm)");
    println!("  M0 pen swaps={m0_count}, gcode max line={max_line_len} chars");
    assert!(
        raw_err > 0.1,
        "expected noticeable unsubdivided SCARA error"
    );
    assert!(
        sub_err < 0.01,
        "expected sub-0.01 mm SCARA error after subdivision"
    );
    Ok(())
}
