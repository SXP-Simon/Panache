use serde_json::Value;
use std::{
    io::Write,
    path::Path,
    process::{Command, Stdio},
};

const BIN: &str = env!("CARGO_BIN_EXE_panache-plot");

#[test]
fn help_exits_zero_and_documents_offline_safety() {
    let out = Command::new(BIN).arg("--help").output().unwrap();
    assert!(
        out.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(stdout.contains("panache-plot"));
    assert!(stdout.contains("--calibration"));
    assert!(stdout.contains("串口"));
}

#[test]
fn calibration_exports_all_six_formats_without_font() {
    for (fmt, check) in [
        (
            "json",
            Box::new(|s: &str| {
                let doc: Value = serde_json::from_str(s).unwrap();
                assert_eq!(doc["format"], "panache-plotter");
                assert_eq!(doc["pages"][0]["blocks"].as_array().unwrap().len(), 4);
            }) as Box<dyn Fn(&str)>,
        ),
        (
            "gcode",
            Box::new(|s: &str| {
                assert!(s.contains("G21\n") && s.contains("M2\n"));
            }),
        ),
        (
            "frame-gcode",
            Box::new(|s: &str| {
                assert!(s.contains("; Pen-up dry-run framing rectangle"));
                assert!(!s.contains("G1 Z"));
            }),
        ),
        (
            "hpgl",
            Box::new(|s: &str| {
                assert!(s.starts_with("IN;\nSP1;\n") && s.ends_with("PU0,0;\nSP0;\n"));
            }),
        ),
        (
            "svg",
            Box::new(|s: &str| {
                assert!(s.contains("<svg") && s.contains(r#"width="148mm""#));
            }),
        ),
        (
            "wsproj",
            Box::new(|s: &str| {
                let doc: Value = serde_json::from_str(s).unwrap();
                assert_eq!(doc["format"], "writerstudio-project");
                assert_eq!(doc["doc"]["objects"].as_array().unwrap().len(), 4);
                assert_eq!(doc["doc"]["page"]["height"], 210.0);
                assert_eq!(doc["doc"]["page"]["preset_name"], "A5");
            }),
        ),
    ] {
        let out = Command::new(BIN)
            .args(["--calibration", "--format", fmt])
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "fmt={fmt} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let text = String::from_utf8(out.stdout).unwrap();
        check(&text);
    }
}

#[test]
fn stdin_to_stdout_pipeline_is_clean_and_deterministic() {
    let dir = tempfile::tempdir().unwrap();
    let svg_font = dir.path().join("mini.svg");
    std::fs::write(
        &svg_font,
        br#"<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg">
  <defs>
    <font id="Mini" horiz-adv-x="600">
      <font-face font-family="Mini" units-per-em="1000" ascent="800" descent="-200"/>
      <glyph unicode=" " horiz-adv-x="280"/>
      <glyph unicode="E" horiz-adv-x="560" d="M 480 700 H 120 V 0 H 480 M 120 350 H 400"/>
      <glyph unicode="m" horiz-adv-x="700" d="M 80 0 V 460 M 80 340 C 160 500 320 480 340 300 V 0 M 340 340 C 420 500 580 480 600 300 V 0"/>
      <glyph unicode="c" horiz-adv-x="520" d="M 460 400 C 120 540 80 -40 460 80"/>
      <glyph unicode="2" horiz-adv-x="560" d="M 100 560 C 180 760 500 700 460 440 L 100 0 H 500"/>
      <glyph unicode="=" horiz-adv-x="520" d="M 80 420 H 440 M 80 240 H 440"/>
    </font>
  </defs>
</svg>"#,
    )
    .unwrap();
    let cjk = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/font_assets/霞鹜文楷.ttf");
    let markdown = "实验公式：$E = mc^2$\n\n⟦ ── ; | U | I | ; ── ; | 1 | 2 | ; ── ⟧\n";

    let run_pipe = |extra: &[&str]| -> Vec<u8> {
        let mut child = Command::new(BIN)
            .args([
                "--font",
                svg_font.to_str().unwrap(),
                "--fallback-font",
                cjk.to_str().unwrap(),
                "--seed",
                "7",
            ])
            .args(extra)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .as_mut()
            .unwrap()
            .write_all(markdown.as_bytes())
            .unwrap();
        let out = child.wait_with_output().unwrap();
        assert!(
            out.status.success(),
            "args={extra:?} stderr={}",
            String::from_utf8_lossy(&out.stderr)
        );
        out.stdout
    };

    let j1 = run_pipe(&["--format", "json", "--max-segment-mm", "1.5"]);
    let j2 = run_pipe(&["--format", "json", "--max-segment-mm", "1.5"]);
    assert_eq!(j1, j2, "same --seed must be byte-identical");
    let doc: Value = serde_json::from_slice(&j1).unwrap();
    assert_eq!(doc["format"], "panache-plotter");
    assert!(doc["pages"][0]["stats"]["strokes"].as_u64().unwrap() > 10);
    assert!(doc["pages"][0]["stats"]["native_strokes"].as_u64().unwrap() > 0);

    let gcode = String::from_utf8(run_pipe(&[
        "--format",
        "gcode",
        "--lift",
        "servo",
        "--merge-gap-mm",
        "0.18",
        "--dot-dwell-ms",
        "60",
    ]))
    .unwrap();
    assert!(gcode.contains("M3 S90"));
    assert!(gcode.lines().all(|l| l.len() < 72 && l.is_ascii()));

    let svg =
        String::from_utf8(run_pipe(&["--format", "svg", "--svg-grouping", "by-kind"])).unwrap();
    assert!(svg.contains("<svg") && svg.contains("inkscape:groupmode=\"layer\""));

    let mut axi_child = Command::new(BIN)
        .args([
            "--font",
            cjk.to_str().unwrap(),
            "--paper",
            "a5",
            "--ruled",
            "--format",
            "svg",
            "--svg-grouping",
            "axidraw",
            "--seed",
            "42",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    axi_child
        .stdin
        .as_mut()
        .unwrap()
        .write_all("标题\n\\textcolor{#c8232d}{红笔批注}\n".as_bytes())
        .unwrap();
    let axi_out = axi_child.wait_with_output().unwrap();
    assert!(
        axi_out.status.success(),
        "axidraw stderr={}",
        String::from_utf8_lossy(&axi_out.stderr)
    );
    let axi_svg = String::from_utf8(axi_out.stdout).unwrap();
    assert!(axi_svg.contains(r#"inkscape:label="%0-guide""#));
    assert!(axi_svg.contains(r#"id="panache-ruling-guide""#));
    assert!(axi_svg.contains(r#"id="panache-registration-marks""#));
    assert!(axi_svg.contains(r#"inkscape:label="!pause-pen-2-#c8232d""#));

    let mut prev_child = Command::new(BIN)
        .args([
            "--font",
            cjk.to_str().unwrap(),
            "--paper",
            "a5",
            "--ruled",
            "--format",
            "svg",
            "--svg-grouping",
            "preview",
            "--seed",
            "42",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    prev_child
        .stdin
        .as_mut()
        .unwrap()
        .write_all("标题\n\\textcolor{#c8232d}{红笔批注}\n".as_bytes())
        .unwrap();
    let prev_out = prev_child.wait_with_output().unwrap();
    assert!(
        prev_out.status.success(),
        "preview stderr={}",
        String::from_utf8_lossy(&prev_out.stderr)
    );
    let prev_svg = String::from_utf8(prev_out.stdout).unwrap();
    assert!(prev_svg.contains(r#"inkscape:label="%0-guide""#));
    assert!(prev_svg.contains(r#"inkscape:label="%0-travel""#));
    assert!(prev_svg.contains(r#"inkscape:label="%0-direction""#));
    assert!(prev_svg.contains(r#"id="panache-air-travel""#));
    assert!(prev_svg.contains(r#"id="panache-pen-swap-travel""#));
    assert!(prev_svg.contains(r#"id="panache-start-dots""#));
    assert!(prev_svg.contains(r#"id="panache-direction-chevrons""#));
    assert!(prev_svg.contains(r#"inkscape:label="!pause-pen-2-#c8232d""#));
}

#[test]
fn multipage_selection_stats_hpgl_and_atomic_output_protection() {
    let dir = tempfile::tempdir().unwrap();
    let cjk = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/font_assets/霞鹜文楷.ttf");
    let markdown: String = (1..=25)
        .map(|i| format!("第{i}行实验记录：观察笔画顺序与换页。"))
        .collect::<Vec<_>>()
        .join("\n");

    let run_pipe = |extra: &[&str]| -> std::process::Output {
        let mut child = Command::new(BIN)
            .args([
                "--font",
                cjk.to_str().unwrap(),
                "--font-size",
                "64",
                "--line-spacing",
                "120",
                "--seed",
                "11",
            ])
            .args(extra)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .as_mut()
            .unwrap()
            .write_all(markdown.as_bytes())
            .unwrap();
        child.wait_with_output().unwrap()
    };

    let all_out = run_pipe(&["--all-pages", "--format", "json", "--stats"]);
    assert!(
        all_out.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&all_out.stderr)
    );
    let doc: Value = serde_json::from_slice(&all_out.stdout).unwrap();
    assert!(doc["pages"].as_array().unwrap().len() >= 2);
    let stderr = String::from_utf8(all_out.stderr).unwrap();
    assert!(stderr.contains("pages="), "stderr={stderr}");

    let p1 = run_pipe(&["--page", "1", "--format", "svg"]);
    let p2 = run_pipe(&["--page", "2", "--format", "svg"]);
    assert!(p1.status.success() && p2.status.success());
    assert_ne!(p1.stdout, p2.stdout, "--page 2 must differ from --page 1");

    let hpgl_out = run_pipe(&["--page", "1", "--format", "hpgl"]);
    assert!(
        hpgl_out.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&hpgl_out.stderr)
    );
    let hpgl = String::from_utf8(hpgl_out.stdout).unwrap();
    assert!(hpgl.starts_with("IN;\nSP1;\n") && hpgl.ends_with("PU0,0;\nSP0;\n"));

    let existing = dir.path().join("existing.gcode");
    let missing = dir.path().join("missing.gcode");
    std::fs::write(&existing, "KEEP").unwrap();
    for target in [&existing, &missing] {
        let out = Command::new(BIN)
            .args([
                "--calibration",
                "--format",
                "gcode",
                "--bed-mm",
                "20,20",
                "-o",
                target.to_str().unwrap(),
            ])
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(1));
        assert!(out.stdout.is_empty());
    }
    assert_eq!(std::fs::read_to_string(&existing).unwrap(), "KEEP");
    assert!(!missing.exists());
}

#[test]
fn broken_pipe_on_stdout_exits_zero_without_stderr() {
    let mut child = Command::new(BIN)
        .args(["--calibration", "--format", "gcode"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    drop(child.stdout.take());
    let out = child.wait_with_output().unwrap();
    assert!(
        out.status.success(),
        "status={:?} stderr={}",
        out.status,
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        out.stderr.is_empty(),
        "unexpected stderr={}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn invalid_cli_arguments_return_exit_code_2_and_empty_stdout() {
    for args in [
        vec!["--no-such-flag"],
        vec!["--format", "json"],
        vec!["--calibration", "--page", "2"],
        vec!["--calibration", "--all-pages"],
        vec!["--calibration", "--width-mm", "50"],
        vec!["--calibration", "--font", "dummy.ttf"],
        vec!["--font", "dummy.ttf", "--format", "gcode", "--all-pages"],
        vec![
            "--calibration",
            "--format",
            "gcode",
            "--dot-dwell-ms",
            "2500",
        ],
        vec![
            "--calibration",
            "--format",
            "hpgl",
            "--velocity-cm-s",
            "200",
        ],
        vec![
            "--calibration",
            "--format",
            "json",
            "--max-segment-mm",
            "80",
        ],
        vec!["--font", "dummy.ttf", "--pen-mm", "9"],
        vec!["--font", "dummy.ttf", "--page", "201"],
        vec![
            "--font",
            "dummy.ttf",
            "--width-mm",
            "1000",
            "--height-mm",
            "100",
        ],
        vec!["--calibration", "--raw"],
        vec!["--calibration", "--hand-drawn-tables"],
    ] {
        let out = Command::new(BIN).args(&args).output().unwrap();
        assert_eq!(
            out.status.code(),
            Some(2),
            "args={args:?} status={:?} stderr={}",
            out.status,
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(out.stdout.is_empty(), "args={args:?} polluted stdout");
    }
}

#[test]
fn markdown_latex_preprocessing_and_builtin_math_subsets() {
    let dir = tempfile::tempdir().unwrap();
    let svg_font = dir.path().join("mini.svg");
    std::fs::write(
        &svg_font,
        br#"<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg">
  <defs>
    <font id="Mini" horiz-adv-x="600">
      <font-face font-family="Mini" units-per-em="1000" ascent="800" descent="-200"/>
      <glyph unicode=" " horiz-adv-x="280"/>
      <glyph unicode="E" horiz-adv-x="560" d="M 480 700 H 120 V 0 H 480 M 120 350 H 400"/>
      <glyph unicode="m" horiz-adv-x="700" d="M 80 0 V 460 M 80 340 C 160 500 320 480 340 300 V 0 M 340 340 C 420 500 580 480 600 300 V 0"/>
      <glyph unicode="c" horiz-adv-x="520" d="M 460 400 C 120 540 80 -40 460 80"/>
      <glyph unicode="2" horiz-adv-x="560" d="M 100 560 C 180 760 500 700 460 440 L 100 0 H 500"/>
      <glyph unicode="=" horiz-adv-x="520" d="M 80 420 H 440 M 80 240 H 440"/>
    </font>
  </defs>
</svg>"#,
    )
    .unwrap();
    let cjk = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/font_assets/霞鹜文楷.ttf");

    let run = |args: &[&str], input: &str| -> std::process::Output {
        let mut child = Command::new(BIN)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .as_mut()
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();
        child.wait_with_output().unwrap()
    };

    // 1. Single-line SVG font ONLY (no fallback font): `$E = mc^2$` must have
    // zero centerline strokes (no literal `$` or `^`) and a raised, smaller `2`.
    let formula_out = run(
        &[
            "--font",
            svg_font.to_str().unwrap(),
            "--format",
            "json",
            "--seed",
            "7",
        ],
        "$E = mc^2$",
    );
    assert!(
        formula_out.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&formula_out.stderr)
    );
    let doc: Value = serde_json::from_slice(&formula_out.stdout).unwrap();
    let stats = &doc["pages"][0]["stats"];
    let total = stats["strokes"].as_u64().unwrap();
    let native = stats["native_strokes"].as_u64().unwrap();
    assert!(total > 0 && native == total, "stats={stats}");
    let strokes = doc["pages"][0]["blocks"][0]["strokes"].as_array().unwrap();
    let bbox = |s: &Value| -> (f64, f64, f64, f64) {
        let pts = s["pts"].as_array().unwrap();
        let (mut min_x, mut min_y, mut max_x, mut max_y) = (
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        );
        for p in pts {
            let x = p[0].as_f64().unwrap();
            let y = p[1].as_f64().unwrap();
            min_x = min_x.min(x);
            min_y = min_y.min(y);
            max_x = max_x.max(x);
            max_y = max_y.max(y);
        }
        (min_x, min_y, max_x, max_y)
    };
    let e_box = strokes
        .iter()
        .map(bbox)
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .unwrap();
    let two_box = strokes
        .iter()
        .map(bbox)
        .max_by(|a, b| a.2.total_cmp(&b.2))
        .unwrap();
    let e_h = e_box.3 - e_box.1;
    let two_h = two_box.3 - two_box.1;
    assert!(
        two_box.3 < e_box.3,
        "expected raised superscript: E={e_box:?} 2={two_box:?}"
    );
    assert!(
        two_h < e_h * 0.85,
        "expected smaller superscript: e_h={e_h} two_h={two_h}"
    );

    // 2. Compare default prep vs `--raw` with CJK fallback: `--raw` emits extra
    // centerline strokes for literal `$` and `^`.
    let prepped_with_cjk = run(
        &[
            "--font",
            svg_font.to_str().unwrap(),
            "--fallback-font",
            cjk.to_str().unwrap(),
            "--format",
            "json",
            "--seed",
            "7",
        ],
        "$E = mc^2$",
    );
    let raw_with_cjk = run(
        &[
            "--font",
            svg_font.to_str().unwrap(),
            "--fallback-font",
            cjk.to_str().unwrap(),
            "--raw",
            "--format",
            "json",
            "--seed",
            "7",
        ],
        "$E = mc^2$",
    );
    assert!(prepped_with_cjk.status.success() && raw_with_cjk.status.success());
    let prep_doc: Value = serde_json::from_slice(&prepped_with_cjk.stdout).unwrap();
    let raw_doc: Value = serde_json::from_slice(&raw_with_cjk.stdout).unwrap();
    assert!(
        raw_doc["pages"][0]["stats"]["strokes"].as_u64().unwrap()
            > prep_doc["pages"][0]["stats"]["strokes"].as_u64().unwrap(),
        "--raw must keep literal $ and ^ strokes"
    );

    // 3. Fraction + blackboard subset (without extra math font) + GFM pipe table.
    let stem_md = "## 欧姆定律\n\n$$\\frac{U}{I} = R, \\quad x \\in \\mathbb{R}$$\n\n| U | I |\n|---|---|\n| 2 | 1 |\n";
    let stem_out = run(
        &[
            "--font",
            cjk.to_str().unwrap(),
            "--hand-drawn-tables",
            "--format",
            "json",
            "--seed",
            "9",
        ],
        stem_md,
    );
    assert!(
        stem_out.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&stem_out.stderr)
    );
    let stem_doc: Value = serde_json::from_slice(&stem_out.stdout).unwrap();
    assert!(
        stem_doc["pages"][0]["stats"]["native_strokes"]
            .as_u64()
            .unwrap()
            >= 4
    );
}

#[test]
fn docx_raw_and_pdf_inputs_export_clean_svg() {
    let docx = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/documents/stem/stem-homework.docx");
    let pdf = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/documents/stem/stem-lab-notes.pdf");
    let cjk = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/font_assets/霞鹜文楷.ttf");
    for extra in [
        vec!["-i", docx.to_str().unwrap()],
        vec!["-i", docx.to_str().unwrap(), "--raw"],
        vec!["-i", pdf.to_str().unwrap()],
    ] {
        let out = Command::new(BIN)
            .args(&extra)
            .args(["--font", cjk.to_str().unwrap(), "--format", "svg"])
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "extra={extra:?} stderr={}",
            String::from_utf8_lossy(&out.stderr)
        );
        let svg = String::from_utf8(out.stdout).unwrap();
        assert!(svg.contains("<svg") && svg.contains("<path"));
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(
            stderr.is_empty() || stderr.lines().all(|l| l.starts_with("document_warning=")),
            "unexpected stderr={stderr}"
        );
    }
}

#[test]
fn calibration_fiducials_roundtrip_into_two_point_align_framing_and_hpgl() {
    let parse_pair = |stats: &str, key: &str| -> [f64; 2] {
        let tok = stats
            .split_whitespace()
            .find_map(|w| w.strip_prefix(key))
            .unwrap_or_else(|| panic!("missing {key} in stderr: {stats}"));
        let (x, y) = tok.split_once(',').unwrap();
        [x.parse().unwrap(), y.parse().unwrap()]
    };
    let rotate_shift = |[x, y]: [f64; 2], deg: f64, off: [f64; 2]| -> [f64; 2] {
        let (s, c) = deg.to_radians().sin_cos();
        [c * x - s * y + off[0], s * x + c * y + off[1]]
    };

    for origin in ["bottom-left", "top-left"] {
        let cal = Command::new(BIN)
            .args([
                "--calibration",
                "--origin",
                origin,
                "--format",
                "gcode",
                "--stats",
            ])
            .output()
            .unwrap();
        assert!(cal.status.success());
        let stats = String::from_utf8(cal.stderr).unwrap();
        let pa = parse_pair(&stats, "fiducial_a_mm=");
        let pb = parse_pair(&stats, "fiducial_b_mm=");
        let ma = rotate_shift(pa, 12.0, [40.0, 20.0]);
        let mb = rotate_shift(pb, 12.0, [40.0, 20.0]);
        let align_arg = format!(
            "{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3}",
            pa[0], pa[1], pb[0], pb[1], ma[0], ma[1], mb[0], mb[1]
        );

        let g_out = Command::new(BIN)
            .args([
                "--calibration",
                "--origin",
                origin,
                "--format",
                "frame-pause-gcode",
                "--two-point-align",
                &align_arg,
            ])
            .output()
            .unwrap();
        assert!(
            g_out.status.success(),
            "origin={origin} stderr={}",
            String::from_utf8_lossy(&g_out.stderr)
        );
        let gcode = String::from_utf8(g_out.stdout).unwrap();
        assert!(gcode.contains("mode=frame_then_pause"));
        assert!(gcode.contains("; Pen-up dry-run framing rectangle"));
        assert!(gcode.contains("M0\n"));
        // First framing edge follows the 12-degree rotated sheet direction.
        let mut frame_pts = Vec::new();
        let mut in_frame = false;
        for line in gcode.lines() {
            if line == "; Pen-up dry-run framing rectangle" {
                in_frame = true;
                continue;
            }
            if in_frame {
                if !line.starts_with("G0 X") && !line.starts_with("G1 X") {
                    break;
                }
                let mut x = 0.0_f64;
                let mut y = 0.0_f64;
                for tok in line.split_whitespace() {
                    if let Some(v) = tok.strip_prefix('X') {
                        x = v.parse().unwrap();
                    } else if let Some(v) = tok.strip_prefix('Y') {
                        y = v.parse().unwrap();
                    }
                }
                frame_pts.push([x, y]);
                if frame_pts.len() == 5 {
                    break;
                }
            }
        }
        assert_eq!(frame_pts.len(), 5);
        let angle = (frame_pts[1][1] - frame_pts[0][1])
            .atan2(frame_pts[1][0] - frame_pts[0][0])
            .to_degrees();
        assert!((angle - 12.0).abs() < 0.2, "origin={origin} angle={angle}");

        let h_out = Command::new(BIN)
            .args([
                "--calibration",
                "--origin",
                origin,
                "--format",
                "hpgl",
                "--two-point-align",
                &align_arg,
            ])
            .output()
            .unwrap();
        assert!(
            h_out.status.success(),
            "origin={origin} stderr={}",
            String::from_utf8_lossy(&h_out.stderr)
        );
        let hpgl = String::from_utf8(h_out.stdout).unwrap();
        assert!(hpgl.is_ascii() && hpgl.starts_with("IN;\nSP1;\n"));
        assert!(hpgl.lines().all(|l| l.len() < 72 && l.ends_with(';')));
        let target_a = [(ma[0] * 40.0).round() as i64, (ma[1] * 40.0).round() as i64];
        let mut saw_a = false;
        let mut min_x = i64::MAX;
        let mut max_x = i64::MIN;
        let mut pen_pos: Option<[i64; 2]> = None;
        for line in hpgl.lines() {
            if let Some(rest) = line.strip_prefix("PU").and_then(|s| s.strip_suffix(';')) {
                let nums: Vec<i64> = rest
                    .split(',')
                    .filter_map(|t| t.parse::<i64>().ok())
                    .collect();
                if nums.len() >= 2 {
                    pen_pos = Some([nums[nums.len() - 2], nums[nums.len() - 1]]);
                }
                continue;
            }
            let Some(rest) = line.strip_prefix("PD").and_then(|s| s.strip_suffix(';')) else {
                continue;
            };
            let nums: Vec<i64> = rest
                .split(',')
                .filter_map(|t| t.parse::<i64>().ok())
                .collect();
            for pair in nums.chunks_exact(2) {
                let [ux, uy] = [pair[0], pair[1]];
                min_x = min_x.min(ux);
                max_x = max_x.max(ux);
                if let Some([px, py]) = pen_pos {
                    min_x = min_x.min(px);
                    max_x = max_x.max(px);
                    let mx = (px + ux) / 2;
                    let my = (py + uy) / 2;
                    if (mx - target_a[0]).abs() <= 3 && (my - target_a[1]).abs() <= 3 {
                        saw_a = true;
                    }
                }
                pen_pos = Some([ux, uy]);
            }
        }
        assert!(
            saw_a,
            "origin={origin} missing rotated fiducial A {target_a:?} in HP-GL"
        );
        assert!(
            min_x < max_x && max_x > (ma[0].max(mb[0]) * 40.0) as i64 - 10,
            "origin={origin} unexpected HP-GL X bounds {min_x}..{max_x}"
        );
    }

    // Invalid alignment / framing flags exit with code 2 and empty stdout.
    for args in [
        vec!["--calibration", "--origin", "center"],
        vec!["--calibration", "--offset-mm", "10"],
        vec!["--calibration", "--angle-deg", "200"],
        vec!["--calibration", "--two-point-align", "1,2,3"],
        vec![
            "--calibration",
            "--two-point-align",
            "0,0,10,0,0,0,10,0",
            "--offset-mm",
            "1,0",
        ],
        vec![
            "--calibration",
            "--format",
            "frame-pause-gcode",
            "--all-pages",
        ],
        vec![
            "--calibration",
            "--format",
            "svg",
            "--origin",
            "bottom-left",
        ],
        vec!["--calibration", "--format", "json", "--angle-deg", "5"],
    ] {
        let out = Command::new(BIN).args(&args).output().unwrap();
        assert_eq!(
            out.status.code(),
            Some(2),
            "args={args:?} status={:?} stderr={}",
            out.status,
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(out.stdout.is_empty());
    }
}

#[test]
fn out_dir_batch_exports_multipage_manifest_and_matches_single_page() {
    let dir = tempfile::tempdir().unwrap();
    let batch_dir = dir.path().join("batch-gcode");
    let json_dir = dir.path().join("batch-json");
    let cjk = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/font_assets/霞鹜文楷.ttf");
    let text = "第一页：欧姆定律 $U = IR$\n---\n第二页：焦耳定律 $Q = I^2 R t$\n";

    let out = Command::new(BIN)
        .args([
            "--font",
            cjk.to_str().unwrap(),
            "--format",
            "gcode",
            "--out-dir",
            batch_dir.to_str().unwrap(),
            "--stats",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .and_then(|mut child| {
            child
                .stdin
                .take()
                .unwrap()
                .write_all(text.as_bytes())
                .unwrap();
            child.wait_with_output()
        })
        .unwrap();
    assert!(
        out.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(out.stdout.is_empty());
    let manifest: Value =
        serde_json::from_slice(&std::fs::read(batch_dir.join("manifest.json")).unwrap()).unwrap();
    assert_eq!(manifest["format"], "gcode");
    assert_eq!(manifest["pages"], 2);
    let files = manifest["files"].as_array().unwrap();
    assert_eq!(files.len(), 2);
    assert_eq!(files[0]["file"], "page-001.gcode");
    assert_eq!(files[1]["file"], "page-002.gcode");
    assert!(files[1]["strokes"].as_u64().unwrap() > 0);
    let batch_p2 = std::fs::read_to_string(batch_dir.join("page-002.gcode")).unwrap();

    // Must match single-page `--page 2` byte-for-byte.
    let single_p2 = Command::new(BIN)
        .args([
            "--font",
            cjk.to_str().unwrap(),
            "--format",
            "gcode",
            "--page",
            "2",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .and_then(|mut child| {
            child
                .stdin
                .take()
                .unwrap()
                .write_all(text.as_bytes())
                .unwrap();
            child.wait_with_output()
        })
        .unwrap();
    assert!(single_p2.status.success());
    assert_eq!(
        batch_p2,
        String::from_utf8(single_p2.stdout).unwrap(),
        "--out-dir page-002.gcode must match --page 2 output"
    );

    // Book format (`json`) emits `book.plotter.json` + `manifest.json`.
    let jout = Command::new(BIN)
        .args([
            "--font",
            cjk.to_str().unwrap(),
            "--format",
            "json",
            "--out-dir",
            json_dir.to_str().unwrap(),
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .and_then(|mut child| {
            child
                .stdin
                .take()
                .unwrap()
                .write_all(text.as_bytes())
                .unwrap();
            child.wait_with_output()
        })
        .unwrap();
    assert!(jout.status.success());
    let jmanifest: Value =
        serde_json::from_slice(&std::fs::read(json_dir.join("manifest.json")).unwrap()).unwrap();
    assert_eq!(jmanifest["pages"], 2);
    assert_eq!(jmanifest["files"][0]["file"], "book.plotter.json");
    let book: Value =
        serde_json::from_slice(&std::fs::read(json_dir.join("book.plotter.json")).unwrap())
            .unwrap();
    assert_eq!(book["pages"].as_array().unwrap().len(), 2);

    // Single-page vector format (`svg`) emits `page-001.svg` / `page-002.svg` + `manifest.json`.
    let svg_dir = dir.path().join("batch-svg");
    let sout = Command::new(BIN)
        .args([
            "--font",
            cjk.to_str().unwrap(),
            "--format",
            "svg",
            "--out-dir",
            svg_dir.to_str().unwrap(),
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .and_then(|mut child| {
            child
                .stdin
                .take()
                .unwrap()
                .write_all(text.as_bytes())
                .unwrap();
            child.wait_with_output()
        })
        .unwrap();
    assert!(
        sout.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&sout.stderr)
    );
    let smanifest: Value =
        serde_json::from_slice(&std::fs::read(svg_dir.join("manifest.json")).unwrap()).unwrap();
    assert_eq!(smanifest["format"], "svg");
    assert_eq!(smanifest["pages"], 2);
    assert_eq!(smanifest["files"][0]["file"], "page-001.svg");
    assert_eq!(smanifest["files"][1]["file"], "page-002.svg");
    assert!(
        std::fs::read_to_string(svg_dir.join("page-002.svg"))
            .unwrap()
            .contains("<svg ")
    );

    // Frame mode reports effective pen_down_mm == 0 in manifest.json matching G-code header.
    let frame_dir = dir.path().join("batch-frame");
    let fout = Command::new(BIN)
        .args([
            "--font",
            cjk.to_str().unwrap(),
            "--format",
            "frame-gcode",
            "--out-dir",
            frame_dir.to_str().unwrap(),
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .and_then(|mut child| {
            child
                .stdin
                .take()
                .unwrap()
                .write_all(text.as_bytes())
                .unwrap();
            child.wait_with_output()
        })
        .unwrap();
    assert!(
        fout.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&fout.stderr)
    );
    let fmanifest: Value =
        serde_json::from_slice(&std::fs::read(frame_dir.join("manifest.json")).unwrap()).unwrap();
    assert_eq!(fmanifest["files"][0]["pen_down_mm"], 0.0);
    assert!(fmanifest["files"][0]["air_travel_mm"].as_f64().unwrap() > 0.0);

    // Calibration --out-dir --stats includes fiducial coordinates on stderr.
    let cal_dir = dir.path().join("batch-cal");
    let cout = Command::new(BIN)
        .args([
            "--calibration",
            "--format",
            "gcode",
            "--stats",
            "--out-dir",
            cal_dir.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(cout.status.success());
    let cerr = String::from_utf8_lossy(&cout.stderr);
    assert!(cerr.contains("fiducial_a_mm="), "stderr={cerr}");
    assert!(cerr.contains("fiducial_b_mm="), "stderr={cerr}");

    // Atomic batch staging: if page 2 exceeds bed bounds, page 1 and manifest are not written.
    let fail_dir = dir.path().join("batch-fail");
    let fail_out = Command::new(BIN)
        .args([
            "--font",
            cjk.to_str().unwrap(),
            "--format",
            "gcode",
            "--bed-mm",
            "10,10",
            "--out-dir",
            fail_dir.to_str().unwrap(),
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .and_then(|mut child| {
            child
                .stdin
                .take()
                .unwrap()
                .write_all(text.as_bytes())
                .unwrap();
            child.wait_with_output()
        })
        .unwrap();
    assert_eq!(fail_out.status.code(), Some(1));
    assert!(!fail_dir.join("page-001.gcode").exists());
    assert!(!fail_dir.join("manifest.json").exists());

    // Invalid flag combinations fail with exit code 2.
    for args in [
        vec![
            "--calibration",
            "--out-dir",
            batch_dir.to_str().unwrap(),
            "-o",
            "x.gcode",
        ],
        vec![
            "--calibration",
            "--out-dir",
            batch_dir.to_str().unwrap(),
            "-o",
            "-",
        ],
        vec!["--calibration", "--out-dir", ""],
        vec![
            "--calibration",
            "--out-dir",
            batch_dir.to_str().unwrap(),
            "--page",
            "1",
        ],
    ] {
        let bad = Command::new(BIN).args(&args).output().unwrap();
        assert_eq!(bad.status.code(), Some(2), "args={args:?}");
        assert!(bad.stdout.is_empty());
    }
}

#[test]
fn version_list_papers_and_landscape_preset_overrides() {
    let ver = Command::new(BIN).arg("--version").output().unwrap();
    assert!(ver.status.success());
    let ver_out = String::from_utf8(ver.stdout).unwrap();
    assert!(ver_out.starts_with("panache-plot "));
    assert!(ver_out.contains(handwriting_core::app_version()));

    let short_ver = Command::new(BIN).arg("-V").output().unwrap();
    assert_eq!(short_ver.stdout, ver_out.as_bytes());

    let papers = Command::new(BIN).arg("--list-papers").output().unwrap();
    assert!(papers.status.success());
    let ptext = String::from_utf8(papers.stdout).unwrap();
    assert!(ptext.contains("A4\t210x297 mm"));
    assert!(ptext.contains("A5\t148x210 mm"));
    assert!(ptext.contains("Letter\t215.9x279.4 mm"));

    let cal_land = Command::new(BIN)
        .args(["--calibration", "--paper", "a5-landscape", "-f", "json"])
        .output()
        .unwrap();
    assert!(
        cal_land.status.success(),
        "{}",
        String::from_utf8_lossy(&cal_land.stderr)
    );
    let doc: Value = serde_json::from_slice(&cal_land.stdout).unwrap();
    assert_eq!(doc["pages"][0]["width_mm"], 210.0);
    assert_eq!(doc["pages"][0]["height_mm"], 148.0);
    assert_eq!(doc["pages"][0]["preset_name"], "A5");

    // Explicit --width-mm overrides only width from --paper letter.
    let letter_override = Command::new(BIN)
        .args([
            "--calibration",
            "--paper",
            "letter",
            "--width-mm",
            "200",
            "-f",
            "json",
        ])
        .output()
        .unwrap();
    assert!(
        letter_override.status.success(),
        "{}",
        String::from_utf8_lossy(&letter_override.stderr)
    );
    let doc: Value = serde_json::from_slice(&letter_override.stdout).unwrap();
    assert_eq!(doc["pages"][0]["width_mm"], 200.0);
    assert_eq!(doc["pages"][0]["height_mm"], 279.4);
}

#[test]
fn kinematics_flags_support_reversed_servo_spring_z_and_hpgl_carousel_toggle() {
    let dir = tempfile::tempdir().unwrap();
    let cjk = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/font_assets/霞鹜文楷.ttf");

    // Reversed Marlin servo linkage (pen_up=120 > pen_down=45) on pin 2.
    let servo = Command::new(BIN)
        .args([
            "--calibration",
            "-f",
            "gcode",
            "--lift",
            "servo",
            "--servo-dialect",
            "marlin-m280",
            "--servo-pin",
            "2",
            "--pen-up",
            "120",
            "--pen-down",
            "45",
            "--servo-dwell-ms",
            "200",
            "--draw-feed",
            "1200",
            "--travel-feed",
            "4200",
            "--accel",
            "800",
            "--no-corner-slowdown",
        ])
        .output()
        .unwrap();
    assert!(
        servo.status.success(),
        "{}",
        String::from_utf8_lossy(&servo.stderr)
    );
    let sg = String::from_utf8(servo.stdout).unwrap();
    assert!(sg.contains("M280 P2 S120"), "{sg}");
    assert!(sg.contains("M280 P2 S45"), "{sg}");
    assert!(sg.contains("G4 P200"), "{sg}");
    assert!(sg.contains("F1200"), "{sg}");
    assert!(sg.contains("F4200"), "{sg}");

    // Z spring-pen with pressure + taper.
    let z = Command::new(BIN)
        .args([
            "--calibration",
            "-f",
            "gcode",
            "--lift",
            "z",
            "--pen-up",
            "4.5",
            "--pen-down",
            "-0.2",
            "--z-feed",
            "900",
            "--z-pressure-mm",
            "0.8",
            "--taper-mm",
            "1.5",
        ])
        .output()
        .unwrap();
    assert!(z.status.success(), "{}", String::from_utf8_lossy(&z.stderr));
    let zg = String::from_utf8(z.stdout).unwrap();
    assert!(zg.contains("Z4.5"), "{zg}");
    assert!(zg.contains("F900"), "{zg}");
    assert!(zg.contains("Z-0."), "{zg}");

    // Multi-color Markdown via \textcolor{red}{...} -> HP-GL carousel vs --no-pen-carousel.
    let input = "正题 A\n\\textcolor{red}{批注 B}\n";
    let run_hpgl = |extra: &[&str]| -> String {
        let mut child = Command::new(BIN)
            .args([
                "--font",
                cjk.to_str().unwrap(),
                "--ink-color",
                "black",
                "--width-mm",
                "120",
                "--height-mm",
                "80",
                "--font-size",
                "44",
                "--seed",
                "0",
                "-f",
                "hpgl",
            ])
            .args(extra)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();
        let out = child.wait_with_output().unwrap();
        assert!(
            out.status.success(),
            "stderr={}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap()
    };
    let with_carousel = run_hpgl(&[]);
    let no_carousel = run_hpgl(&["--no-pen-carousel"]);
    assert!(with_carousel.contains("SP2;"), "{with_carousel}");
    assert!(!no_carousel.contains("SP2;"), "{no_carousel}");
    assert!(no_carousel.contains("SP1;"), "{no_carousel}");

    // --out-dir --pen-layers splits page into isolated single-pen G-code files + manifest.
    let layer_dir = dir.path().join("layers");
    let mut child = Command::new(BIN)
        .args([
            "--font",
            cjk.to_str().unwrap(),
            "--ink-color",
            "black",
            "--width-mm",
            "120",
            "--height-mm",
            "80",
            "--font-size",
            "44",
            "--seed",
            "0",
            "-f",
            "gcode",
            "--pause-on-color",
            "--out-dir",
            layer_dir.to_str().unwrap(),
            "--pen-layers",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let layer_out = child.wait_with_output().unwrap();
    assert!(
        layer_out.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&layer_out.stderr)
    );
    let manifest: Value =
        serde_json::from_slice(&std::fs::read(layer_dir.join("manifest.json")).unwrap()).unwrap();
    assert_eq!(manifest["pen_layers"], true);
    let pen_files = manifest["files"][0]["pen_files"].as_array().unwrap();
    assert_eq!(pen_files.len(), 2, "{manifest}");
    let p1 = layer_dir.join("page-001-pen1-1f2430.gcode");
    let p2 = layer_dir.join("page-001-pen2-c8232d.gcode");
    assert!(p1.is_file(), "{manifest}");
    assert!(p2.is_file(), "{manifest}");
    // Isolated pen files must not contain redundant M0 swaps.
    assert!(!std::fs::read_to_string(&p1).unwrap().contains("\nM0\n"));
    assert!(!std::fs::read_to_string(&p2).unwrap().contains("\nM0\n"));
    let sum_strokes: u64 = pen_files
        .iter()
        .map(|f| f["strokes"].as_u64().unwrap())
        .sum();
    assert_eq!(
        sum_strokes,
        manifest["files"][0]["strokes"].as_u64().unwrap()
    );

    // --inspect on multi-page colored Markdown with page breaks and structured math returns compact vertex-free preflight JSON.
    let multi = "第1页 $x^2 + \\textcolor{red}{\\frac{1}{2}}$\n---\n第2页 $\\textcolor{#1d5fa7}{\\sqrt{z}}$\n";
    let mut child = Command::new(BIN)
        .args([
            "--font",
            cjk.to_str().unwrap(),
            "--ink-color",
            "black",
            "--width-mm",
            "120",
            "--height-mm",
            "80",
            "--font-size",
            "44",
            "--seed",
            "0",
            "-f",
            "gcode",
            "--inspect",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(multi.as_bytes())
        .unwrap();
    let insp = child.wait_with_output().unwrap();
    assert!(
        insp.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&insp.stderr)
    );
    let insp_text = String::from_utf8(insp.stdout).unwrap();
    assert!(!insp_text.contains("\"pts\""), "{insp_text}");
    let insp_doc: Value = serde_json::from_str(&insp_text).unwrap();
    assert_eq!(insp_doc["format"], "panache-plot-inspect");
    assert_eq!(insp_doc["page_count"], 2);
    assert_eq!(insp_doc["pens"].as_array().unwrap().len(), 3, "{insp_doc}");
    assert!(
        insp_doc["totals"]["pen_down_mm"].as_f64().unwrap() > 0.0,
        "{insp_doc}"
    );
    assert_eq!(
        insp_doc["pages"][0]["ink_bbox_mm"]
            .as_array()
            .unwrap()
            .len(),
        4
    );

    // --calibration --inspect includes fiducials_mm for both origins.
    let cal_insp = Command::new(BIN)
        .args(["--calibration", "--inspect"])
        .output()
        .unwrap();
    assert!(cal_insp.status.success());
    let cal_doc: Value = serde_json::from_slice(&cal_insp.stdout).unwrap();
    assert!(cal_doc["fiducials_mm"]["top_left"]["a"].is_array());
    assert!(cal_doc["fiducials_mm"]["bottom_left"]["b"].is_array());

    // Flag conflicts exit with code 2.
    for args in [
        vec!["--calibration", "--lift", "z", "--servo-pin", "1"],
        vec!["--calibration", "--lift", "z", "--servo-dwell-ms", "150"],
        vec!["--calibration", "--lift", "z", "--servo-dialect", "grbl-m3"],
        vec!["--calibration", "--lift", "servo", "--z-pressure-mm", "0.5"],
        vec!["--calibration", "--lift", "servo", "--z-feed", "900"],
        vec!["--calibration", "--lift", "servo", "--taper-mm", "1.0"],
        vec!["--calibration", "--lift", "servo", "--pen-up", "30.5"],
        vec!["--calibration", "--pen-layers", "-f", "gcode"],
        vec![
            "--calibration",
            "--out-dir",
            layer_dir.to_str().unwrap(),
            "--pen-layers",
            "-f",
            "json",
        ],
        vec![
            "--calibration",
            "--inspect",
            "--out-dir",
            layer_dir.to_str().unwrap(),
        ],
        vec!["--calibration", "--paper", "unknown-size"],
        vec!["--calibration", "--ink-color", "not-a-color"],
        vec!["--calibration", "--inspect", "--origin", "top-left"],
    ] {
        let bad = Command::new(BIN).args(&args).output().unwrap();
        assert_eq!(
            bad.status.code(),
            Some(2),
            "expected exit 2 for {args:?}, got {:?}",
            bad.status.code()
        );
    }

    // Nested exact-span \textcolor selects inner color; color matching --ink-color stays single-pen.
    let nested = "a \\textcolor{red}{\\textcolor{blue}{y}} \\textcolor{black}{b}\n";
    let mut child = Command::new(BIN)
        .args([
            "--font",
            cjk.to_str().unwrap(),
            "--ink-color",
            "black",
            "--width-mm",
            "120",
            "--height-mm",
            "80",
            "--font-size",
            "44",
            "--seed",
            "0",
            "--draw-feed",
            "900",
            "--inspect",
            "--stats",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(nested.as_bytes())
        .unwrap();
    let nested_out = child.wait_with_output().unwrap();
    assert!(
        nested_out.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&nested_out.stderr)
    );
    let nested_doc: Value = serde_json::from_slice(&nested_out.stdout).unwrap();
    let nested_pens = nested_doc["pens"].as_array().unwrap();
    assert_eq!(nested_pens.len(), 2, "{nested_doc}");
    assert!(
        nested_pens.iter().any(|p| p["color"] == "#1d5fa7"),
        "{nested_doc}"
    );
    assert!(
        !nested_pens.iter().any(|p| p["color"] == "#c8232d"),
        "{nested_doc}"
    );
    let stderr_str = String::from_utf8(nested_out.stderr).unwrap();
    let expected_est = nested_doc["totals"]["estimated_seconds"].as_f64().unwrap();
    assert!(
        stderr_str.contains(&format!("est_seconds={expected_est:.1}")),
        "stderr={stderr_str} json={nested_doc}"
    );

    // --pen-layers works for svg and hpgl as well.
    for (fmt, ext) in [("svg", "svg"), ("hpgl", "hpgl")] {
        let out_d = dir.path().join(format!("layers-{fmt}"));
        let mut c = Command::new(BIN)
            .args([
                "--font",
                cjk.to_str().unwrap(),
                "--ink-color",
                "black",
                "--width-mm",
                "120",
                "--height-mm",
                "80",
                "--font-size",
                "44",
                "--seed",
                "0",
                "-f",
                fmt,
                "--out-dir",
                out_d.to_str().unwrap(),
                "--pen-layers",
                "--stats",
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        c.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
        let o = c.wait_with_output().unwrap();
        assert!(
            o.status.success(),
            "{fmt}: {}",
            String::from_utf8_lossy(&o.stderr)
        );
        let mf: Value =
            serde_json::from_slice(&std::fs::read(out_d.join("manifest.json")).unwrap()).unwrap();
        assert_eq!(
            mf["files"][0]["pen_files"].as_array().unwrap().len(),
            2,
            "{mf}"
        );
        assert!(out_d.join(format!("page-001-pen1-1f2430.{ext}")).is_file());
        assert!(out_d.join(format!("page-001-pen2-c8232d.{ext}")).is_file());
    }
}

#[test]
fn dot_dab_cli_flag_expands_dots_and_rejects_calibration() {
    let bad = Command::new(BIN)
        .args(["--calibration", "--dot-dab"])
        .output()
        .unwrap();
    assert_eq!(bad.status.code(), Some(2));
    assert!(bad.stdout.is_empty());

    let dir = tempfile::tempdir().unwrap();
    let svg_font = dir.path().join("dot_cli.svg");
    std::fs::write(
        &svg_font,
        r##"<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg"><defs>
<font id="DotCli" horiz-adv-x="500">
<font-face font-family="DotCli" units-per-em="1000" ascent="800" descent="-200"/>
<glyph unicode="i" horiz-adv-x="320" d="M160 0 L160 450 M160 620 L160 621"/>
<glyph unicode="." horiz-adv-x="280" d="M140 20 L141 20"/>
</font></defs></svg>"##,
    )
    .unwrap();

    let run = |extra: &[&str]| -> Value {
        let mut child = Command::new(BIN)
            .args([
                "--font",
                svg_font.to_str().unwrap(),
                "--width-mm",
                "120",
                "--height-mm",
                "80",
                "--font-size",
                "48",
                "--seed",
                "0",
                "-f",
                "json",
            ])
            .args(extra)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child.stdin.take().unwrap().write_all(b"i.\n").unwrap();
        let out = child.wait_with_output().unwrap();
        assert!(
            out.status.success(),
            "stderr={}",
            String::from_utf8_lossy(&out.stderr)
        );
        serde_json::from_slice(&out.stdout).unwrap()
    };

    let off = run(&[]);
    let on = run(&["--dot-dab"]);
    let off_lens: Vec<usize> = off["pages"][0]["blocks"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|b| b["strokes"].as_array().unwrap().iter())
        .map(|s| s["pts"].as_array().unwrap().len())
        .collect();
    let on_lens: Vec<usize> = on["pages"][0]["blocks"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|b| b["strokes"].as_array().unwrap().iter())
        .map(|s| s["pts"].as_array().unwrap().len())
        .collect();
    assert_eq!(
        off_lens.iter().filter(|&&n| n == 2).count(),
        3,
        "{off_lens:?}"
    );
    assert_eq!(
        on_lens.iter().filter(|&&n| n == 2).count(),
        1,
        "{on_lens:?}"
    );
    assert_eq!(
        on_lens.iter().filter(|&&n| n == 7).count(),
        2,
        "{on_lens:?}"
    );
    assert!(
        on["pages"][0]["stats"]["pen_down_mm"].as_f64().unwrap()
            > off["pages"][0]["stats"]["pen_down_mm"].as_f64().unwrap() + 0.5
    );
}

#[test]
fn klipper_grblhal_and_park_mm_cli_support() {
    let cjk = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/font_assets/霞鹜文楷.ttf");
    let text = "AB\n\\textcolor{#c8232d}{CD}\n";

    // Klipper dual-pen with custom rear-bed park coordinate.
    let mut klipper_child = Command::new(BIN)
        .args([
            "--font",
            cjk.to_str().unwrap(),
            "--format",
            "gcode",
            "--lift",
            "servo",
            "--servo-dialect",
            "klipper-set-servo",
            "--pause-on-color",
            "--park-mm",
            "0,180",
            "--seed",
            "42",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    klipper_child
        .stdin
        .take()
        .unwrap()
        .write_all(text.as_bytes())
        .unwrap();
    let klipper_out = klipper_child.wait_with_output().unwrap();
    assert!(
        klipper_out.status.success(),
        "{}",
        String::from_utf8_lossy(&klipper_out.stderr)
    );
    let klipper = String::from_utf8(klipper_out.stdout).unwrap();
    assert!(klipper.contains("; Panache Offline Klipper G-code\n"));
    assert!(klipper.contains("; Lift: klipper_set_servo"));
    assert!(klipper.contains("; Park: 0, 180 mm\n"));
    assert!(klipper.contains("SET_SERVO SERVO=pen ANGLE=30\n"));
    assert!(klipper.contains("SET_SERVO SERVO=pen ANGLE=90\n"));
    assert!(klipper.contains("G4 P120\n"));
    assert_eq!(klipper.matches("G0 X0 Y180\n").count(), 2);
    assert_eq!(klipper.matches("PAUSE\n").count(), 1);
    assert!(
        !klipper.contains("\nM0\n") && !klipper.contains("\nM5\n") && !klipper.contains("\nM2\n")
    );
    assert!(klipper.is_ascii() && klipper.lines().all(|l| l.len() < 72));

    // grblHAL M68 immediate analog output with custom port and Q values.
    let mut hal_child = Command::new(BIN)
        .args([
            "--font",
            cjk.to_str().unwrap(),
            "--format",
            "gcode",
            "--lift",
            "servo",
            "--servo-dialect",
            "grblhal-m68",
            "--servo-pin",
            "1",
            "--pen-up",
            "25",
            "--pen-down",
            "80",
            "--seed",
            "42",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    hal_child.stdin.take().unwrap().write_all(b"AB\n").unwrap();
    let hal_out = hal_child.wait_with_output().unwrap();
    assert!(
        hal_out.status.success(),
        "{}",
        String::from_utf8_lossy(&hal_out.stderr)
    );
    let hal = String::from_utf8(hal_out.stdout).unwrap();
    assert!(hal.contains("; Panache Offline grblHAL G-code\n"));
    assert!(hal.contains("; Lift: grblhal_m68"));
    assert!(hal.contains("M68 E1 Q25\n"));
    assert!(hal.contains("M68 E1 Q80\n"));
    assert!(hal.contains("G4 P0.12\n"));
    assert!(hal.contains("\nM2\n") && !hal.contains("\nM5\n"));

    // --inspect -f gcode --park-mm succeeds.
    let insp_ok = Command::new(BIN)
        .args([
            "--calibration",
            "--inspect",
            "--format",
            "gcode",
            "--park-mm",
            "0,180",
        ])
        .output()
        .unwrap();
    assert!(
        insp_ok.status.success(),
        "{}",
        String::from_utf8_lossy(&insp_ok.stderr)
    );

    // Invalid --park-mm usage exits with code 2 (including non-G-code --inspect).
    for args in [
        vec!["--calibration", "--format", "svg", "--park-mm", "0,180"],
        vec!["--calibration", "--inspect", "--park-mm", "0,180"],
        vec![
            "--calibration",
            "--inspect",
            "--format",
            "svg",
            "--park-mm",
            "0,180",
        ],
        vec![
            "--calibration",
            "--format",
            "gcode",
            "--park-mm",
            "250,0",
            "--bed-mm",
            "200,200",
        ],
    ] {
        let bad = Command::new(BIN).args(&args).output().unwrap();
        assert_eq!(
            bad.status.code(),
            Some(2),
            "expected exit 2 for {args:?}, got {:?} ({})",
            bad.status.code(),
            String::from_utf8_lossy(&bad.stderr)
        );
    }
}

#[test]
fn hpgl_force_park_mm_and_frame_hpgl_work_end_to_end() {
    let dir = tempfile::tempdir().unwrap();
    // 1. Standard HP-GL with VS, FS, and custom park_mm.
    let hpgl_out = Command::new(BIN)
        .args([
            "--calibration",
            "--format",
            "hpgl",
            "--velocity-cm-s",
            "15",
            "--hpgl-force",
            "4",
            "--park-mm",
            "140,195",
            "--bed-mm",
            "210,297",
        ])
        .output()
        .unwrap();
    assert!(
        hpgl_out.status.success(),
        "{}",
        String::from_utf8_lossy(&hpgl_out.stderr)
    );
    let hpgl = String::from_utf8(hpgl_out.stdout).unwrap();
    assert!(hpgl.starts_with("IN;\nVS15;\nFS4;\nSP1;\n"));
    assert!(hpgl.ends_with("PU5600,7800;\nSP0;\n"));
    assert!(hpgl.contains("PD"));

    // 2. Rotated frame-hpgl emits only PU corners + park + SP0 with zero PD.
    let frame_out = Command::new(BIN)
        .args([
            "--calibration",
            "--format",
            "frame-hpgl",
            "--angle-deg",
            "10",
            "--velocity-cm-s",
            "20",
            "--hpgl-force",
            "2",
            "--park-mm",
            "10,20",
        ])
        .output()
        .unwrap();
    assert!(
        frame_out.status.success(),
        "{}",
        String::from_utf8_lossy(&frame_out.stderr)
    );
    let frame = String::from_utf8(frame_out.stdout).unwrap();
    let lines: Vec<&str> = frame.lines().collect();
    assert_eq!(lines[0], "IN;");
    assert_eq!(lines[1], "VS20;");
    assert_eq!(lines[2], "FS2;");
    assert_eq!(lines[3], "SP1;");
    assert_eq!(lines.len(), 11, "unexpected frame-hpgl lines: {lines:?}");
    assert_eq!(lines[4], lines[8]);
    assert_ne!(lines[4], lines[5]);
    assert_eq!(lines[9], "PU400,800;");
    assert_eq!(lines[10], "SP0;");
    assert!(!frame.contains("PD"));

    // 3. --inspect accepts --park-mm on both hpgl and frame-hpgl, and frame-hpgl reports zero pen_down_mm.
    for fmt in ["hpgl", "frame-hpgl"] {
        let insp = Command::new(BIN)
            .args([
                "--calibration",
                "--inspect",
                "--format",
                fmt,
                "--park-mm",
                "0,180",
            ])
            .output()
            .unwrap();
        assert!(
            insp.status.success(),
            "inspect {fmt} failed: {}",
            String::from_utf8_lossy(&insp.stderr)
        );
        if fmt == "frame-hpgl" {
            let insp_json: Value = serde_json::from_slice(&insp.stdout).unwrap();
            assert_eq!(insp_json["totals"]["pen_down_mm"].as_f64(), Some(0.0));
            assert!(
                insp_json["totals"]["air_travel_mm"]
                    .as_f64()
                    .is_some_and(|v| v > 0.0),
                "expected positive air_travel_mm for frame-hpgl, got {insp_json}"
            );
        }
    }

    // 4. --out-dir writes manifest format frame-hpgl and .hpgl file.
    let out_dir = dir.path().join("batch");
    let batch = Command::new(BIN)
        .args([
            "--calibration",
            "--format",
            "frame-hpgl",
            "--out-dir",
            out_dir.to_str().unwrap(),
            "--park-mm",
            "5,5",
        ])
        .output()
        .unwrap();
    assert!(
        batch.status.success(),
        "{}",
        String::from_utf8_lossy(&batch.stderr)
    );
    let manifest: Value =
        serde_json::from_slice(&std::fs::read(out_dir.join("manifest.json")).unwrap()).unwrap();
    assert_eq!(manifest["format"], "frame-hpgl");
    assert_eq!(manifest["files"][0]["file"], "page-001.hpgl");
    assert_eq!(manifest["files"][0]["pen_down_mm"].as_f64(), Some(0.0));
    let batch_hpgl = std::fs::read_to_string(out_dir.join("page-001.hpgl")).unwrap();
    assert!(!batch_hpgl.contains("PD"));
    assert!(batch_hpgl.ends_with("PU200,200;\nSP0;\n"));

    // 5. Invalid force, bed-overflow park, and frame-hpgl + --pen-layers exit with code 2.
    let bad_dir = dir.path().join("bad-pen-layers");
    for args in [
        vec!["--calibration", "--format", "hpgl", "--hpgl-force", "0"],
        vec!["--calibration", "--format", "hpgl", "--hpgl-force", "9"],
        vec![
            "--calibration",
            "--format",
            "hpgl",
            "--park-mm",
            "250,0",
            "--bed-mm",
            "200,200",
        ],
        vec![
            "--calibration",
            "--format",
            "frame-hpgl",
            "--pen-layers",
            "--out-dir",
            bad_dir.to_str().unwrap(),
        ],
        vec!["--calibration", "--format", "frame-hpgl", "--all-pages"],
    ] {
        let bad = Command::new(BIN).args(&args).output().unwrap();
        assert_eq!(
            bad.status.code(),
            Some(2),
            "expected exit 2 for {args:?}, got {:?} ({})",
            bad.status.code(),
            String::from_utf8_lossy(&bad.stderr)
        );
    }
}

#[test]
fn physical_mm_ruled_sheet_aligns_ruling_lines_margins_and_inspect() {
    let font = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/font_assets/霞鹜文楷.ttf");
    let sample = "实验记录：物理横格纸对齐测试\n第一行：$E = mc^2$\n第二行：测量值 9.81 m/s^2\n";
    let run_cli = |args: &[&str], input: &str| {
        let mut child = Command::new(BIN)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();
        child.wait_with_output().unwrap()
    };

    // 1. A5 ruled sheet with exact 24 + k*8 mm lines, 4.6 mm font, and 14 mm side margins.
    let json_out = run_cli(
        &[
            "--font",
            font.to_str().unwrap(),
            "--paper",
            "a5",
            "--first-line-y-mm",
            "24",
            "--line-spacing-mm",
            "8",
            "--font-size-mm",
            "4.6",
            "--margin-mm",
            "0,14,16,14",
            "--seed",
            "42",
            "-f",
            "json",
        ],
        sample,
    );
    assert!(
        json_out.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&json_out.stderr)
    );
    let doc: Value = serde_json::from_slice(&json_out.stdout).unwrap();
    let page = &doc["pages"][0];
    assert_eq!(page["width_mm"].as_f64(), Some(148.0));
    assert_eq!(page["height_mm"].as_f64(), Some(210.0));
    let guide = &page["guide"];
    assert_eq!(guide["style"], "lines");
    assert_eq!(guide["top_margin_mm"].as_f64(), Some(24.0));
    assert_eq!(guide["line_spacing_mm"].as_f64(), Some(8.0));
    assert_eq!(guide["left_margin_mm"].as_f64(), Some(14.0));
    assert_eq!(guide["right_margin_mm"].as_f64(), Some(14.0));
    let rulings: Vec<f64> = guide["ruling_y_mm"]
        .as_array()
        .unwrap()
        .iter()
        .take(4)
        .map(|v| v.as_f64().unwrap())
        .collect();
    assert_eq!(rulings, [24.0, 32.0, 40.0, 48.0]);
    let bbox = page["stats"]["ink_bbox_mm"].as_array().unwrap();
    let min_x = bbox[0].as_f64().unwrap();
    let max_x = bbox[2].as_f64().unwrap();
    assert!(
        min_x >= 13.5 && max_x <= 134.5,
        "expected ink strictly within 14 mm side margins, got [{min_x}, {max_x}]"
    );

    // 2. AxiDraw SVG emits matching %0-guide ruling lines at y=24, 32, 40.
    let svg_out = run_cli(
        &[
            "--font",
            font.to_str().unwrap(),
            "--paper",
            "a5",
            "--first-line-y-mm",
            "24",
            "--line-spacing-mm",
            "8",
            "--font-size-mm",
            "4.6",
            "--margin-mm",
            "0,14,16,14",
            "--seed",
            "42",
            "--svg-grouping",
            "axidraw",
            "-f",
            "svg",
        ],
        sample,
    );
    assert!(
        svg_out.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&svg_out.stderr)
    );
    let svg = String::from_utf8(svg_out.stdout).unwrap();
    assert!(svg.contains("%0-guide"), "missing AxiDraw %0-guide layer");
    assert!(
        svg.contains("id=\"panache-ruling-guide\""),
        "missing ruling guide path"
    );
    for seg in ["M14 24L134 24", "M14 32L134 32", "M14 40L134 40"] {
        assert!(
            svg.contains(seg),
            "missing ruling segment {seg} in SVG guide layer"
        );
    }

    // 3. --inspect reports ruling_mm when ruled and omits it when unruled.
    let insp_ruled = run_cli(
        &[
            "--font",
            font.to_str().unwrap(),
            "--paper",
            "a5",
            "--first-line-y-mm",
            "24",
            "--line-spacing-mm",
            "8",
            "--font-size-mm",
            "4.6",
            "--margin-mm",
            "0,14,16,14",
            "--seed",
            "42",
            "--inspect",
        ],
        sample,
    );
    assert!(insp_ruled.status.success());
    let insp_doc: Value = serde_json::from_slice(&insp_ruled.stdout).unwrap();
    assert_eq!(insp_doc["pages"][0]["ruling_mm"]["first_line_y_mm"], 24.0);
    assert_eq!(insp_doc["pages"][0]["ruling_mm"]["line_spacing_mm"], 8.0);
    assert_eq!(insp_doc["pages"][0]["ruling_mm"]["line_count"], 22);

    let insp_blank = run_cli(
        &[
            "--font",
            font.to_str().unwrap(),
            "--paper",
            "a5",
            "--seed",
            "42",
            "--inspect",
        ],
        sample,
    );
    assert!(insp_blank.status.success());
    let blank_doc: Value = serde_json::from_slice(&insp_blank.stdout).unwrap();
    assert!(blank_doc["pages"][0].get("ruling_mm").is_none());

    // 4. --line-spacing-mm alone on A3 auto-scales font proportionally and uses exact sheet height.
    let a3_out = run_cli(
        &[
            "--font",
            font.to_str().unwrap(),
            "--paper",
            "a3",
            "--line-spacing-mm",
            "8",
            "--ruled",
            "--seed",
            "42",
            "--inspect",
        ],
        "A3 横格测试\n",
    );
    assert!(
        a3_out.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&a3_out.stderr)
    );
    let a3_doc: Value = serde_json::from_slice(&a3_out.stdout).unwrap();
    assert_eq!(a3_doc["pages"][0]["width_mm"].as_f64(), Some(297.0));
    assert!(
        (a3_doc["pages"][0]["height_mm"].as_f64().unwrap() - 420.0).abs() <= 0.15,
        "unexpected A3 height: {}",
        a3_doc["pages"][0]["height_mm"]
    );
    assert_eq!(a3_doc["pages"][0]["ruling_mm"]["line_spacing_mm"], 8.0);

    // 5. Invalid combinations return exit code 2 and empty stdout.
    for bad_args in [
        vec![
            "--font",
            font.to_str().unwrap(),
            "--font-size",
            "34",
            "--font-size-mm",
            "5",
        ],
        vec![
            "--font",
            font.to_str().unwrap(),
            "--line-spacing",
            "60",
            "--line-spacing-mm",
            "8",
        ],
        vec![
            "--font",
            font.to_str().unwrap(),
            "--first-line-y-mm",
            "6",
            "--line-spacing-mm",
            "8",
        ],
        vec!["--font", font.to_str().unwrap(), "--margin-mm", "1,2,3"],
        vec!["--calibration", "--line-spacing-mm", "8"],
    ] {
        let bad = Command::new(BIN).args(&bad_args).output().unwrap();
        assert_eq!(
            bad.status.code(),
            Some(2),
            "expected exit 2 for {bad_args:?}, got {:?}",
            bad.status.code()
        );
        assert!(
            bad.stdout.is_empty(),
            "expected empty stdout for {bad_args:?}"
        );
    }
}

#[test]
fn stroke_range_resumes_mid_page_preserving_partition_align_and_carousel() {
    let font = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/font_assets/霞鹜文楷.ttf");
    let sample = "第一行：断点续写测试 $E = mc^2$\n第二行：\\textcolor{#c8232d}{红色批注}\n";
    let run_cli = |args: &[&str], input: &str| {
        let mut child = Command::new(BIN)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();
        child.wait_with_output().unwrap()
    };
    let flatten_json_strokes = |doc: &Value| -> Vec<Value> {
        doc["pages"][0]["blocks"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|b| b["strokes"].as_array().unwrap().iter().cloned())
            .collect()
    };
    let parse_gcode_strokes = |gcode: &str| -> Vec<Vec<String>> {
        let mut strokes = Vec::new();
        let mut current: Option<Vec<String>> = None;
        let mut last_xy: Option<String> = None;
        for line in gcode.lines() {
            if let Some(rest) = line.strip_prefix("G0 X") {
                if rest.contains(" Y") {
                    last_xy = Some(format!(
                        "X{}",
                        rest.split_whitespace()
                            .take(2)
                            .collect::<Vec<_>>()
                            .join(" ")
                    ));
                }
            } else if line.starts_with("G1 Z") {
                if line.contains("F")
                    && !line.starts_with("G0 Z")
                    && let Some(start) = last_xy.clone()
                {
                    current = Some(vec![start]);
                }
            } else if line.starts_with("G0 Z") {
                if let Some(s) = current.take() {
                    strokes.push(s);
                }
            } else if let Some(rest) = line.strip_prefix("G1 X")
                && let Some(cur) = current.as_mut()
            {
                let xy = format!(
                    "X{}",
                    rest.split_whitespace()
                        .take(2)
                        .collect::<Vec<_>>()
                        .join(" ")
                );
                cur.push(xy);
            }
        }
        if let Some(s) = current {
            strokes.push(s);
        }
        strokes
    };

    // 1. JSON full vs head (..K), tail ((K+1)..), and single (K..=K).
    let full_json_out = run_cli(
        &[
            "--font",
            font.to_str().unwrap(),
            "-f",
            "json",
            "--seed",
            "42",
        ],
        sample,
    );
    assert!(
        full_json_out.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&full_json_out.stderr)
    );
    let full_doc: Value = serde_json::from_slice(&full_json_out.stdout).unwrap();
    let full_strokes = flatten_json_strokes(&full_doc);
    let total = full_strokes.len();
    assert!(total >= 20, "expected >= 20 strokes, got {total}");
    let split_k = total / 2;
    let head_arg = format!("..{split_k}");
    let tail_arg = format!("{}..", split_k + 1);
    let single_arg = format!("{split_k}..={split_k}");

    let head_out = run_cli(
        &[
            "--font",
            font.to_str().unwrap(),
            "-f",
            "json",
            "--seed",
            "42",
            "--stroke-range",
            &head_arg,
        ],
        sample,
    );
    let tail_out = run_cli(
        &[
            "--font",
            font.to_str().unwrap(),
            "-f",
            "json",
            "--seed",
            "42",
            "--stroke-range",
            &tail_arg,
        ],
        sample,
    );
    let single_out = run_cli(
        &[
            "--font",
            font.to_str().unwrap(),
            "-f",
            "json",
            "--seed",
            "42",
            "--stroke-range",
            &single_arg,
        ],
        sample,
    );
    assert!(head_out.status.success());
    assert!(tail_out.status.success());
    assert!(single_out.status.success());

    let head_doc: Value = serde_json::from_slice(&head_out.stdout).unwrap();
    let tail_doc: Value = serde_json::from_slice(&tail_out.stdout).unwrap();
    let single_doc: Value = serde_json::from_slice(&single_out.stdout).unwrap();

    // Schema-level sanity checks on sliced panache-plotter v1 JSON.
    for (doc, expected) in [
        (&head_doc, split_k),
        (&tail_doc, total - split_k),
        (&single_doc, 1),
    ] {
        assert_eq!(doc["format"], "panache-plotter");
        assert_eq!(doc["version"], 1);
        assert_eq!(doc["units"], "mm");
        assert_eq!(doc["origin"], "top_left");
        assert_eq!(
            doc["pages"][0]["stats"]["strokes"].as_u64(),
            Some(expected as u64)
        );
        let strokes = flatten_json_strokes(doc);
        assert_eq!(strokes.len(), expected);
        let pen_count = doc["pages"][0]["pens"].as_array().unwrap().len();
        for s in &strokes {
            let p_idx = s["pen_index"].as_u64().unwrap() as usize;
            assert!((1..=pen_count).contains(&p_idx));
            assert_eq!(
                s["pts"].as_array().unwrap().len(),
                s["pressure"].as_array().unwrap().len()
            );
        }
    }

    let head_s = flatten_json_strokes(&head_doc);
    let tail_s = flatten_json_strokes(&tail_doc);
    let single_s = flatten_json_strokes(&single_doc);
    assert_eq!(head_s.len() + tail_s.len(), total);
    let mut joined = head_s.clone();
    joined.extend(tail_s.clone());
    for (i, (got, exp)) in joined.iter().zip(full_strokes.iter()).enumerate() {
        assert_eq!(got["pts"], exp["pts"], "pts mismatch at stroke {i}");
        assert_eq!(
            got["pressure"], exp["pressure"],
            "pressure mismatch at stroke {i}"
        );
        assert_eq!(got["color"], exp["color"], "color mismatch at stroke {i}");
        assert_eq!(got["kind"], exp["kind"], "kind mismatch at stroke {i}");
    }
    assert_eq!(single_s[0]["pts"], full_strokes[split_k - 1]["pts"]);

    // 2. Aligned G-code resume preserves exact transformed (X, Y) coordinates and header metadata.
    let align = "10,10,110,10,15,12,114.8,17.2";
    let gcode_full_out = run_cli(
        &[
            "--font",
            font.to_str().unwrap(),
            "-f",
            "gcode",
            "--two-point-align",
            align,
            "--seed",
            "42",
        ],
        sample,
    );
    let gcode_tail_out = run_cli(
        &[
            "--font",
            font.to_str().unwrap(),
            "-f",
            "gcode",
            "--two-point-align",
            align,
            "--seed",
            "42",
            "--stroke-range",
            &tail_arg,
        ],
        sample,
    );
    assert!(gcode_full_out.status.success());
    assert!(gcode_tail_out.status.success());
    let gcode_full = String::from_utf8(gcode_full_out.stdout).unwrap();
    let gcode_tail = String::from_utf8(gcode_tail_out.stdout).unwrap();
    assert!(!gcode_full.contains("; Stroke range:"));
    assert!(gcode_tail.contains(&format!(
        "; Stroke range: {}..{total} ({}/{total})\n",
        split_k + 1,
        total - split_k
    )));
    assert!(gcode_tail.is_ascii() && gcode_tail.lines().all(|l| l.len() < 72));
    let full_g_strokes = parse_gcode_strokes(&gcode_full);
    let tail_g_strokes = parse_gcode_strokes(&gcode_tail);
    assert_eq!(full_g_strokes.len(), total);
    assert_eq!(tail_g_strokes, full_g_strokes[split_k..].to_vec());

    // 3. Multi-color HP-GL resume inside the 2nd color preserves SP2; carousel slot.
    let red_hex = "#c8232d";
    let red_start = full_strokes
        .iter()
        .position(|s| s["color"].as_str() == Some(red_hex))
        .expect("expected red strokes")
        + 1;
    let first_pen_count = full_doc["pages"][0]["pens"][0]["strokes"].as_u64().unwrap() as usize;
    let red_range = format!("{}..", first_pen_count + 1);
    assert!(red_start > 1);
    let hpgl_full_out = run_cli(
        &[
            "--font",
            font.to_str().unwrap(),
            "-f",
            "hpgl",
            "--seed",
            "42",
        ],
        sample,
    );
    let hpgl_red_out = run_cli(
        &[
            "--font",
            font.to_str().unwrap(),
            "-f",
            "hpgl",
            "--seed",
            "42",
            "--stroke-range",
            &red_range,
        ],
        sample,
    );
    assert!(hpgl_full_out.status.success());
    assert!(hpgl_red_out.status.success());
    let hpgl_full = String::from_utf8(hpgl_full_out.stdout).unwrap();
    let hpgl_red = String::from_utf8(hpgl_red_out.stdout).unwrap();
    assert!(hpgl_red.contains("SP2;\n"), "expected SP2; in:\n{hpgl_red}");
    assert!(
        !hpgl_red.contains("SP1;\n"),
        "must not reset to SP1; on resume"
    );
    let full_sp2 = hpgl_full.split_once("SP2;\n").expect("SP2 in full hpgl").1;
    let red_sp2 = hpgl_red
        .split_once("SP2;\n")
        .expect("SP2 in resumed hpgl")
        .1;
    assert_eq!(red_sp2, full_sp2);

    // 4. frame-gcode and --inspect --stats report stroke_range cleanly.
    let frame_out = run_cli(
        &[
            "--font",
            font.to_str().unwrap(),
            "-f",
            "frame-gcode",
            "--seed",
            "42",
            "--stroke-range",
            &tail_arg,
        ],
        sample,
    );
    assert!(frame_out.status.success());
    let frame_txt = String::from_utf8(frame_out.stdout).unwrap();
    assert!(frame_txt.contains(&format!(
        "; Stroke range: {}..{total} ({}/{total})\n",
        split_k + 1,
        total - split_k
    )));
    assert!(frame_txt.contains("; Pen-up dry-run framing rectangle\n"));
    assert!(!frame_txt.contains("G1 Z0 "));

    let insp_out = run_cli(
        &[
            "--font",
            font.to_str().unwrap(),
            "--seed",
            "42",
            "--stroke-range",
            &tail_arg,
            "--inspect",
            "--stats",
        ],
        sample,
    );
    assert!(insp_out.status.success());
    let insp: Value = serde_json::from_slice(&insp_out.stdout).unwrap();
    assert_eq!(insp["selected_page"], 1);
    assert_eq!(insp["stroke_range"]["start"], split_k + 1);
    assert_eq!(insp["stroke_range"]["end"], total);
    assert_eq!(insp["stroke_range"]["selected_strokes"], total - split_k);
    assert_eq!(insp["stroke_range"]["total_strokes"], total);
    assert_eq!(insp["pages"][0]["stroke_range"], insp["stroke_range"]);
    assert_eq!(insp["totals"]["strokes"], total - split_k);
    let insp_stderr = String::from_utf8_lossy(&insp_out.stderr);
    assert!(
        insp_stderr.contains(&format!("stroke_range={}..{total}/{total}", split_k + 1)),
        "missing stroke_range in stderr: {insp_stderr}"
    );

    // 4b. Additional modes: gcode --pause-on-color, hpgl --no-pen-carousel, frame-pause-gcode,
    // sliced svg & wsproj (no leaked internal metadata), and --page 2 on a 2-page manuscript.
    let gc_color_out = run_cli(
        &[
            "--font",
            font.to_str().unwrap(),
            "-f",
            "gcode",
            "--pause-on-color",
            "--seed",
            "42",
            "--stroke-range",
            &red_range,
        ],
        sample,
    );
    assert!(gc_color_out.status.success());
    let gc_color = String::from_utf8(gc_color_out.stdout).unwrap();
    assert!(gc_color.contains("; Pen 1: #c8232d\n"), "{gc_color}");
    assert!(gc_color.contains(&format!(
        "; Stroke range: {}..{total} ({}/{total})\n",
        first_pen_count + 1,
        total - first_pen_count
    )));

    let hpgl_single_out = run_cli(
        &[
            "--font",
            font.to_str().unwrap(),
            "-f",
            "hpgl",
            "--no-pen-carousel",
            "--seed",
            "42",
            "--stroke-range",
            &tail_arg,
        ],
        sample,
    );
    assert!(hpgl_single_out.status.success());
    let hpgl_single = String::from_utf8(hpgl_single_out.stdout).unwrap();
    assert!(hpgl_single.contains("SP1;\n") && !hpgl_single.contains("SP2;\n"));

    let fp_out = run_cli(
        &[
            "--font",
            font.to_str().unwrap(),
            "-f",
            "frame-pause-gcode",
            "--seed",
            "42",
            "--stroke-range",
            &tail_arg,
        ],
        sample,
    );
    assert!(fp_out.status.success());
    let fp_txt = String::from_utf8(fp_out.stdout).unwrap();
    assert!(fp_txt.contains("; Stroke range:"));
    assert!(fp_txt.contains("; Pen-up dry-run framing rectangle\n"));
    assert!(fp_txt.contains("\nM0\n"));

    let svg_out = run_cli(
        &[
            "--font",
            font.to_str().unwrap(),
            "-f",
            "svg",
            "--seed",
            "42",
            "--stroke-range",
            &single_arg,
        ],
        sample,
    );
    assert!(svg_out.status.success());
    let svg_txt = String::from_utf8(svg_out.stdout).unwrap();
    assert!(svg_txt.contains("<svg ") && svg_txt.contains("<path id=\"panache\""));

    let ws_out = run_cli(
        &[
            "--font",
            font.to_str().unwrap(),
            "-f",
            "wsproj",
            "--seed",
            "42",
            "--stroke-range",
            &single_arg,
        ],
        sample,
    );
    assert!(ws_out.status.success());
    let ws_txt = String::from_utf8(ws_out.stdout).unwrap();
    assert!(!ws_txt.contains("stroke_range") && !ws_txt.contains("pen_palette"));
    let ws_doc: Value = serde_json::from_str(&ws_txt).unwrap();
    assert_eq!(ws_doc["format"], "writerstudio-project");
    assert_eq!(ws_doc["metadata"]["panache"]["pages"][0]["strokes"], 1);

    let two_page = format!("{}{}", "第一页\n".repeat(16), "第二页续写\n");
    let p2_insp_out = run_cli(
        &[
            "--font",
            font.to_str().unwrap(),
            "--paper",
            "a6",
            "--font-size",
            "48",
            "--page",
            "2",
            "--stroke-range",
            "1..3",
            "--inspect",
            "--seed",
            "42",
        ],
        &two_page,
    );
    assert!(
        p2_insp_out.status.success(),
        "page 2 inspect stderr={}",
        String::from_utf8_lossy(&p2_insp_out.stderr)
    );
    let p2_insp: Value = serde_json::from_slice(&p2_insp_out.stdout).unwrap();
    assert_eq!(p2_insp["selected_page"], 2);
    assert_eq!(p2_insp["pages"][0]["page"], 2);
    assert_eq!(p2_insp["stroke_range"]["start"], 1);
    assert_eq!(p2_insp["stroke_range"]["end"], 3);
    assert_eq!(p2_insp["stroke_range"]["selected_strokes"], 3);

    // 5. Invalid combinations exit with code 2 and empty stdout.
    let dir = tempfile::tempdir().unwrap();
    let out_dir = dir.path().join("batch");
    let over_start = format!("{}..", total + 1);
    let over_end = format!("1..{}", total + 1);
    for bad_args in [
        vec![
            "--font",
            font.to_str().unwrap(),
            "--all-pages",
            "--stroke-range",
            "1..2",
        ],
        vec![
            "--font",
            font.to_str().unwrap(),
            "--out-dir",
            out_dir.to_str().unwrap(),
            "--stroke-range",
            "1..2",
        ],
        vec!["--calibration", "--stroke-range", "0..5"],
        vec!["--calibration", "--stroke-range", "10..5"],
        vec!["--calibration", "--stroke-range", "10..="],
        vec![
            "--font",
            font.to_str().unwrap(),
            "--stroke-range",
            &over_start,
        ],
        vec![
            "--font",
            font.to_str().unwrap(),
            "--stroke-range",
            &over_end,
        ],
    ] {
        let bad = run_cli(&bad_args, sample);
        assert_eq!(
            bad.status.code(),
            Some(2),
            "expected exit 2 for {bad_args:?}, got {:?} ({})",
            bad.status.code(),
            String::from_utf8_lossy(&bad.stderr)
        );
        assert!(
            bad.stdout.is_empty(),
            "expected empty stdout for {bad_args:?}"
        );
    }
}

#[test]
fn cli_gcode_progress_and_stroke_range_resume_closed_loop() {
    let font = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/font_assets/霞鹜文楷.ttf");
    let sample = "墨色第一行 $x+1$\n\\textcolor{#c8232d}{朱批续写 $y=2$}\n";
    let run_cli = |args: &[&str], input: &str| {
        let mut child = Command::new(BIN)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();
        child.wait_with_output().unwrap()
    };
    let parse_marked_strokes = |gcode: &str| -> (usize, Vec<(usize, Vec<String>)>) {
        let mut total = None;
        let mut entries: Vec<(usize, Vec<String>)> = Vec::new();
        let mut cur_id: Option<usize> = None;
        let mut cur_pts: Vec<String> = Vec::new();
        let mut last_xy: Option<String> = None;
        let mut pen_down = false;
        let flush = |cur_id: &mut Option<usize>,
                     cur_pts: &mut Vec<String>,
                     entries: &mut Vec<(usize, Vec<String>)>| {
            if let Some(id) = cur_id.take() {
                assert!(!cur_pts.is_empty(), "empty stroke block {id}");
                entries.push((id, std::mem::take(cur_pts)));
            }
        };
        for line in gcode.lines() {
            if let Some(rest) = line.strip_prefix("; Stroke ") {
                if rest.starts_with("range: ") {
                    continue;
                }
                flush(&mut cur_id, &mut cur_pts, &mut entries);
                let head = rest.split_whitespace().next().unwrap();
                let (id_s, tot_s) = head.split_once('/').unwrap();
                let id: usize = id_s.parse().unwrap();
                let tot: usize = tot_s.parse().unwrap();
                if let Some(prev_tot) = total {
                    assert_eq!(prev_tot, tot);
                } else {
                    total = Some(tot);
                }
                cur_id = Some(id);
                pen_down = false;
            } else if let Some(rest) = line.strip_prefix("G0 X") {
                if rest.contains(" Y") {
                    last_xy = Some(format!(
                        "X{}",
                        rest.split_whitespace()
                            .take(2)
                            .collect::<Vec<_>>()
                            .join(" ")
                    ));
                }
            } else if line.starts_with("G1 Z") {
                if line.contains("F") && cur_id.is_some() {
                    pen_down = true;
                    if let Some(start) = last_xy.clone() {
                        cur_pts.push(start);
                    }
                }
            } else if line.starts_with("G0 Z") {
                pen_down = false;
            } else if let Some(rest) = line.strip_prefix("G1 X")
                && pen_down
            {
                cur_pts.push(format!(
                    "X{}",
                    rest.split_whitespace()
                        .take(2)
                        .collect::<Vec<_>>()
                        .join(" ")
                ));
            }
        }
        flush(&mut cur_id, &mut cur_pts, &mut entries);
        (total.expect("expected ; Stroke K/N markers"), entries)
    };
    let assert_m73_and_m117 = |gcode: &str, expect_m117: bool| {
        let mut m73_pairs: Vec<(u8, u64)> = Vec::new();
        let mut m117_msgs: Vec<String> = Vec::new();
        for line in gcode.lines() {
            if let Some(rest) = line.strip_prefix("M73 P") {
                let (p_s, r_s) = rest.split_once(" R").unwrap();
                let p: u8 = p_s.parse().unwrap();
                let r: u64 = r_s.parse().unwrap();
                assert!(p <= 100, "invalid M73 P{p}");
                if let Some(&(pp, pr)) = m73_pairs.last() {
                    assert!(p >= pp, "M73 P regressed: {pp} -> {p}");
                    assert!(r <= pr, "M73 R increased: {pr} -> {r}");
                }
                m73_pairs.push((p, r));
            } else if let Some(msg) = line.strip_prefix("M117 ") {
                assert!(
                    msg.len() <= 16,
                    "M117 payload exceeds 16 chars ({}): {msg:?}",
                    msg.len()
                );
                m117_msgs.push(msg.to_owned());
            }
        }
        assert!(m73_pairs.len() >= 2, "expected multiple M73 lines");
        assert_eq!(m73_pairs[0].0, 0, "M73 must start at P0");
        assert_eq!(*m73_pairs.last().unwrap(), (100, 0), "M73 must end P100 R0");
        if expect_m117 {
            assert!(!m117_msgs.is_empty(), "expected M117 lines");
        } else {
            assert!(m117_msgs.is_empty(), "unexpected M117 lines: {m117_msgs:?}");
        }
        m117_msgs
    };

    // 1. SinglePen --gcode-progress comments + --stroke-range K.. closed-loop resume.
    let full_c_out = run_cli(
        &[
            "--font",
            font.to_str().unwrap(),
            "-f",
            "gcode",
            "--seed",
            "42",
            "--gcode-progress",
            "comments",
        ],
        sample,
    );
    assert!(
        full_c_out.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&full_c_out.stderr)
    );
    let full_c = String::from_utf8(full_c_out.stdout).unwrap();
    assert!(full_c.is_ascii() && full_c.lines().all(|l| l.len() < 72));
    assert!(!full_c.contains("M73 ") && !full_c.contains("M117 "));
    let (total_c, entries_c) = parse_marked_strokes(&full_c);
    assert!(total_c >= 20, "expected >= 20 strokes, got {total_c}");
    assert_eq!(entries_c.len(), total_c);
    let k = total_c / 2;
    let resume_arg = format!("{k}..");
    let res_c_out = run_cli(
        &[
            "--font",
            font.to_str().unwrap(),
            "-f",
            "gcode",
            "--seed",
            "42",
            "--gcode-progress",
            "comments",
            "--stroke-range",
            &resume_arg,
        ],
        sample,
    );
    assert!(res_c_out.status.success());
    let res_c = String::from_utf8(res_c_out.stdout).unwrap();
    let (res_total_c, res_entries_c) = parse_marked_strokes(&res_c);
    assert_eq!(res_total_c, total_c);
    assert_eq!(res_entries_c[0].0, k);
    assert_eq!(res_entries_c, entries_c[(k - 1)..].to_vec());

    // 2. PauseOnColor --gcode-progress=lcd (equals syntax) + resume inside 2nd color.
    let full_l_out = run_cli(
        &[
            "--font",
            font.to_str().unwrap(),
            "-f",
            "gcode",
            "--pause-on-color",
            "--seed",
            "42",
            "--gcode-progress=lcd",
        ],
        sample,
    );
    assert!(full_l_out.status.success());
    let full_l = String::from_utf8(full_l_out.stdout).unwrap();
    let msgs_full_l = assert_m73_and_m117(&full_l, true);
    assert!(
        msgs_full_l.iter().any(|m| m.starts_with("Pen1 #")),
        "missing Pen1 LCD line: {msgs_full_l:?}"
    );
    assert!(
        msgs_full_l.iter().any(|m| m == "Pen2 #c8232d"),
        "missing Pen2 LCD line: {msgs_full_l:?}"
    );
    let (total_l, entries_l) = parse_marked_strokes(&full_l);
    assert_eq!(total_l, total_c);
    assert!(
        msgs_full_l
            .last()
            .is_some_and(|m| m == &format!("Done {total_l}/{total_l}"))
    );
    let pen2_pos = full_l.find("; Pen 2 -> #c8232d\n").expect("2nd pen marker");
    let first_red_id: usize = full_l[pen2_pos..]
        .lines()
        .find_map(|l| l.strip_prefix("; Stroke "))
        .and_then(|s| s.split('/').next())
        .unwrap()
        .parse()
        .unwrap();
    let red_k = first_red_id + 1;
    assert!(red_k <= total_l);
    let red_arg = format!("{red_k}..");
    let res_l_out = run_cli(
        &[
            "--font",
            font.to_str().unwrap(),
            "-f",
            "gcode",
            "--pause-on-color",
            "--seed",
            "42",
            "--gcode-progress=lcd",
            "--stroke-range",
            &red_arg,
        ],
        sample,
    );
    assert!(res_l_out.status.success());
    let res_l = String::from_utf8(res_l_out.stdout).unwrap();
    let msgs_res_l = assert_m73_and_m117(&res_l, true);
    let (res_total_l, res_entries_l) = parse_marked_strokes(&res_l);
    assert_eq!(res_total_l, total_l);
    assert_eq!(res_entries_l[0].0, red_k);
    assert_eq!(res_entries_l, entries_l[(red_k - 1)..].to_vec());
    assert!(
        msgs_res_l.iter().any(|m| m == "Pen1 #c8232d"),
        "expected resumed LCD Pen1 #c8232d: {msgs_res_l:?}"
    );
    let drawn_red = total_l - red_k + 1;
    assert!(
        msgs_res_l
            .last()
            .is_some_and(|m| m == &format!("Done {drawn_red}/{total_l}"))
    );

    // 3. frame-pause-gcode --gcode-progress lcd emits M73 P0 and M117 Check frame before M0.
    let fp_out = run_cli(
        &[
            "--font",
            font.to_str().unwrap(),
            "-f",
            "frame-pause-gcode",
            "--seed",
            "42",
            "--gcode-progress",
            "lcd",
        ],
        sample,
    );
    assert!(fp_out.status.success());
    let fp_txt = String::from_utf8(fp_out.stdout).unwrap();
    assert_m73_and_m117(&fp_txt, true);
    let chk_pos = fp_txt.find("M117 Check frame\n").expect("M117 Check frame");
    let m0_pos = fp_txt.find("\nM0\n").expect("M0 after framing");
    assert!(chk_pos < m0_pos, "M117 Check frame must precede M0");
    assert!(fp_txt.contains(&format!("; Stroke 1/{total_c}\n")));

    // 4. --out-dir --pen-layers -f gcode --gcode-progress comments propagates to layer files.
    let dir = tempfile::tempdir().unwrap();
    let out_dir = dir.path().join("layers");
    let layer_out = run_cli(
        &[
            "--font",
            font.to_str().unwrap(),
            "-f",
            "gcode",
            "--pen-layers",
            "--out-dir",
            out_dir.to_str().unwrap(),
            "--seed",
            "42",
            "--gcode-progress",
            "comments",
        ],
        sample,
    );
    assert!(
        layer_out.status.success(),
        "pen-layers stderr={}",
        String::from_utf8_lossy(&layer_out.stderr)
    );
    let layer_files: Vec<_> = std::fs::read_dir(&out_dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|ext| ext == "gcode"))
        .collect();
    assert!(layer_files.len() >= 2, "expected >=2 pen layer gcode files");
    for lf in layer_files {
        let content = std::fs::read_to_string(&lf).unwrap();
        assert!(
            content.contains("; Stroke 1/"),
            "missing ; Stroke marker in {}",
            lf.display()
        );
    }

    // 4b. --gcode-progress m73 emits monotonic M73 lines without any M117 LCD messages.
    let m73_out = run_cli(
        &[
            "--font",
            font.to_str().unwrap(),
            "-f",
            "gcode",
            "--seed",
            "42",
            "--gcode-progress",
            "m73",
        ],
        sample,
    );
    assert!(m73_out.status.success());
    let m73_txt = String::from_utf8(m73_out.stdout).unwrap();
    assert_m73_and_m117(&m73_txt, false);

    // 5. Invalid CLI combinations exit with code 2 and empty stdout.
    for bad_args in [
        vec![
            "--font",
            font.to_str().unwrap(),
            "-f",
            "frame-gcode",
            "--gcode-progress",
            "comments",
        ],
        vec![
            "--font",
            font.to_str().unwrap(),
            "-f",
            "hpgl",
            "--gcode-progress",
            "m73",
        ],
        vec![
            "--font",
            font.to_str().unwrap(),
            "-f",
            "svg",
            "--gcode-progress",
            "lcd",
        ],
        vec![
            "--font",
            font.to_str().unwrap(),
            "-f",
            "gcode",
            "--gcode-progress",
            "bogus",
        ],
        vec![
            "--font",
            font.to_str().unwrap(),
            "-f",
            "gcode",
            "--gcode-progress=",
        ],
    ] {
        let bad = run_cli(&bad_args, sample);
        assert_eq!(
            bad.status.code(),
            Some(2),
            "expected exit 2 for {bad_args:?}, got {:?} ({})",
            bad.status.code(),
            String::from_utf8_lossy(&bad.stderr)
        );
        assert!(
            bad.stdout.is_empty(),
            "expected empty stdout for {bad_args:?}"
        );
    }
}

#[test]
fn tikzcd_and_tikzpicture_compile_to_native_vectors_across_formats() {
    let cjk = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/font_assets/霞鹜文楷.ttf");
    let doc = r#"交换图与状态机

\begin{tikzcd}[row sep=small, column sep=normal]
\mathbb{R}^n \rar["T"] \dar["\iota"'] & \mathbb{R}^m \dar["\pi", two heads] \\
A \rar["g", dashed] & B
\end{tikzcd}

$$
\begin{tikzpicture}[scale=1.2]
\node (q0) at (0,0) {$q_0$};
\node (q1) at (3,0) {$q_1$};
\draw[->] (q0) edge[bend left=25] node[above] {$0$} (q1);
\draw[->] (q1) edge[bend left=25] node[below] {$1$} (q0);
\end{tikzpicture}
$$

\begin{tikzpicture}
\node (a) at (0,0) {A};
\draw (0,0) circle (1cm);
\end{tikzpicture}
"#;

    let run_fmt = |fmt: &str| -> String {
        let mut child = Command::new(BIN)
            .args([
                "--font",
                cjk.to_str().unwrap(),
                "--format",
                fmt,
                "--paper",
                "a4",
                "--seed",
                "17",
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(doc.as_bytes())
            .unwrap();
        let out = child.wait_with_output().unwrap();
        assert!(
            out.status.success(),
            "fmt={fmt} stderr={}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap()
    };

    let json_text = run_fmt("json");
    let parsed: Value = serde_json::from_str(&json_text).unwrap();
    let pages = parsed["pages"].as_array().unwrap();
    assert!(!pages.is_empty());

    let mut native_blocks = 0usize;
    let mut native_strokes = 0usize;
    let mut saw_tikzcd_band = false;
    let mut saw_picture_band = false;
    let mut fallback_centerline_blocks = 0usize;
    for page in pages {
        for (bidx, block) in page["blocks"].as_array().unwrap().iter().enumerate() {
            let strokes = block["strokes"].as_array().unwrap();
            let mut block_native = 0usize;
            for stroke in strokes {
                if stroke["kind"] == "native" {
                    block_native += 1;
                    native_strokes += 1;
                    let ys: Vec<f64> = stroke["pts"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|pt| pt[1].as_f64().unwrap())
                        .collect();
                    let y_min = ys.iter().copied().fold(f64::INFINITY, f64::min);
                    if y_min < 68.0 {
                        saw_tikzcd_band = true;
                    } else {
                        saw_picture_band = true;
                    }
                }
            }
            if block_native > 0 {
                native_blocks += 1;
            } else if bidx >= 2 {
                fallback_centerline_blocks += 1;
            }
        }
    }
    assert!(
        native_blocks >= 1 && native_strokes >= 20,
        "expected native strokes across compiled diagrams, got blocks={native_blocks} strokes={native_strokes}"
    );
    assert!(
        saw_tikzcd_band && saw_picture_band,
        "expected native strokes in both tikzcd (<68mm) and tikzpicture (>=68mm) bands"
    );
    assert_eq!(
        fallback_centerline_blocks, 4,
        "expected 4 verbatim centerline text blocks for unsupported circle tikzpicture"
    );

    let svg = run_fmt("svg");
    assert!(svg.contains("<svg") && svg.contains("<path "));

    let gcode = run_fmt("gcode");
    assert!(gcode.contains("G21\n") && gcode.contains("G1 "));

    let hpgl = run_fmt("hpgl");
    assert!(hpgl.starts_with("IN;\nSP1;\n") && hpgl.contains("PD"));

    let wsproj_text = run_fmt("wsproj");
    let wsproj: Value = serde_json::from_str(&wsproj_text).unwrap();
    assert_eq!(wsproj["format"], "writerstudio-project");
    assert!(wsproj["doc"]["objects"].as_array().unwrap().len() >= 2);
}

#[test]
fn list_profiles_and_profile_defaults_with_explicit_flag_overrides() {
    let table_out = Command::new(BIN).arg("--list-profiles").output().unwrap();
    assert!(
        table_out.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&table_out.stderr)
    );
    let table = String::from_utf8(table_out.stdout).unwrap();
    let expected_ids = [
        "writerstudio-z",
        "eleksdraw-servo",
        "idraw-grbl",
        "corexy-marlin",
        "klipper-pen",
        "axidraw-svg",
        "hp7475a",
    ];
    for id in expected_ids {
        assert!(table.contains(id), "table missing profile {id}: {table}");
    }

    for args in [
        ["--list-profiles", "-f", "json"],
        ["-f", "json", "--list-profiles"],
    ] {
        let out = Command::new(BIN).args(args).output().unwrap();
        assert!(
            out.status.success(),
            "args={args:?} stderr={}",
            String::from_utf8_lossy(&out.stderr)
        );
        let doc: Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(doc["format"], "panache-plot-profiles");
        assert_eq!(doc["version"], 1);
        assert_eq!(doc["profiles"].as_array().unwrap().len(), 7);
    }

    let bad_list = Command::new(BIN)
        .args(["--list-profiles", "-f", "gcode"])
        .output()
        .unwrap();
    assert_eq!(bad_list.status.code(), Some(2));

    let bad_list_profile = Command::new(BIN)
        .args(["--list-profiles", "--profile", "unknown-bot"])
        .output()
        .unwrap();
    assert_eq!(bad_list_profile.status.code(), Some(2));

    let bad_list_unknown = Command::new(BIN)
        .args(["--list-profiles", "--unknown"])
        .output()
        .unwrap();
    assert_eq!(bad_list_unknown.status.code(), Some(2));

    let bad_profile = Command::new(BIN)
        .args(["--calibration", "--profile", "unknown-bot"])
        .output()
        .unwrap();
    assert_eq!(bad_profile.status.code(), Some(2));

    let run_ok = |args: &[&str]| -> String {
        let out = Command::new(BIN).args(args).output().unwrap();
        assert!(
            out.status.success(),
            "args={args:?} stderr={}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap()
    };

    let ws_z = run_ok(&["--calibration", "--profile", "writerstudio-z"]);
    assert!(ws_z.contains("G0 Z3") && ws_z.contains("G1 Z0 F600"));
    assert!(ws_z.contains("F1800") && ws_z.contains("F3600"));

    let eleks = run_ok(&["--calibration", "--profile", "ELEKSDRAW_SERVO"]);
    assert!(eleks.contains("M3 S30") && eleks.contains("M3 S90"));
    assert!(eleks.contains("G4 P0.14") && eleks.contains("F1500"));

    let idraw = run_ok(&["--calibration", "--profile", "idraw-grbl"]);
    assert!(idraw.contains("M3 S40") && idraw.contains("M3 S85"));
    assert!(idraw.contains("G4 P0.12") && idraw.contains("F2400"));

    let marlin = run_ok(&["--calibration", "--profile", "corexy-marlin"]);
    assert!(marlin.contains("M280 P0 S45") && marlin.contains("M280 P0 S110"));
    assert!(marlin.contains("M73 P"));

    let marlin_no_prog = run_ok(&[
        "--calibration",
        "--profile",
        "corexy-marlin",
        "--gcode-progress",
        "off",
    ]);
    assert!(marlin_no_prog.contains("M280 P0 S45") && !marlin_no_prog.contains("M73 P"));

    let eleks_z = run_ok(&[
        "--calibration",
        "--profile",
        "eleksdraw-servo",
        "--pen-up",
        "50",
        "--lift",
        "z",
    ]);
    assert!(eleks_z.contains("G0 Z50") && !eleks_z.contains("M3 S"));

    let klipper = run_ok(&["--calibration", "--profile", "klipper-pen"]);
    assert!(klipper.contains("SET_SERVO SERVO=pen ANGLE=35"));
    assert!(klipper.contains("SET_SERVO SERVO=pen ANGLE=95"));
    assert!(klipper.contains("M73 P"));

    let axi = run_ok(&["--calibration", "--profile", "axidraw-svg"]);
    assert!(axi.contains(r#"inkscape:groupmode="layer""#));

    let hp = run_ok(&["--calibration", "--profile", "hp7475a"]);
    assert!(hp.contains("VS20;") && hp.contains("FS3;"));

    // Explicit flags win whether placed before or after `--profile`.
    let before = run_ok(&[
        "--calibration",
        "--draw-feed",
        "1234",
        "--pen-up",
        "55",
        "--profile",
        "eleksdraw-servo",
    ]);
    let after = run_ok(&[
        "--calibration",
        "--profile=eleksdraw_servo",
        "--draw-feed",
        "1234",
        "--pen-up",
        "55",
    ]);
    for gcode in [&before, &after] {
        assert!(gcode.contains("F1234") && !gcode.contains("F1500"));
        assert!(gcode.contains("M3 S55") && !gcode.contains("M3 S30"));
        assert!(gcode.contains("M3 S90"));
    }

    // `--no-pause-on-color` disables profile's default M0 pen-swap pauses regardless of order.
    let font = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/font_assets/霞鹜文楷.ttf");
    let run_stdin = |args: &[&str], input: &str| -> String {
        let mut child = Command::new(BIN)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();
        let out = child.wait_with_output().unwrap();
        assert!(
            out.status.success(),
            "args={args:?} stderr={}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap()
    };
    let multi = "黑\\textcolor{red}{红}\n";
    let with_pause = run_stdin(
        &[
            "--font",
            font.to_str().unwrap(),
            "--profile",
            "eleksdraw-servo",
        ],
        multi,
    );
    assert!(with_pause.contains("\nM0\n") || with_pause.contains("M0 "));
    let no_pause_pre = run_stdin(
        &[
            "--font",
            font.to_str().unwrap(),
            "--no-pause-on-color",
            "--profile",
            "eleksdraw-servo",
        ],
        multi,
    );
    let no_pause_post = run_stdin(
        &[
            "--font",
            font.to_str().unwrap(),
            "--profile",
            "eleksdraw-servo",
            "--no-pause-on-color",
        ],
        multi,
    );
    assert_eq!(no_pause_pre, no_pause_post);
    assert!(!no_pause_pre.contains("\nM0\n") && !no_pause_pre.contains("M0 "));

    // `--inspect` includes canonical `profile` only when `--profile` is active.
    let inspect_with: Value = serde_json::from_str(&run_ok(&[
        "--calibration",
        "--profile",
        "ELEKSDRAW_SERVO",
        "--inspect",
    ]))
    .unwrap();
    assert_eq!(inspect_with["profile"], "eleksdraw-servo");

    let inspect_without: Value =
        serde_json::from_str(&run_ok(&["--calibration", "--inspect"])).unwrap();
    assert!(inspect_without.get("profile").is_none());

    // `--out-dir` manifest records `profile` when active and omits it otherwise.
    let tmp_dir =
        std::env::temp_dir().join(format!("panache-plot-profile-test-{}", std::process::id()));
    let tmp_dir_plain = std::env::temp_dir().join(format!(
        "panache-plot-profile-plain-test-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&tmp_dir);
    let _ = std::fs::remove_dir_all(&tmp_dir_plain);
    let _ = run_ok(&[
        "--calibration",
        "--profile",
        "eleksdraw-servo",
        "--out-dir",
        tmp_dir.to_str().unwrap(),
    ]);
    let manifest: Value =
        serde_json::from_slice(&std::fs::read(tmp_dir.join("manifest.json")).unwrap()).unwrap();
    assert_eq!(manifest["profile"], "eleksdraw-servo");
    let _ = run_ok(&[
        "--calibration",
        "--format",
        "gcode",
        "--out-dir",
        tmp_dir_plain.to_str().unwrap(),
    ]);
    let manifest_plain: Value =
        serde_json::from_slice(&std::fs::read(tmp_dir_plain.join("manifest.json")).unwrap())
            .unwrap();
    assert!(manifest_plain.get("profile").is_none());
    let _ = std::fs::remove_dir_all(&tmp_dir);
    let _ = std::fs::remove_dir_all(&tmp_dir_plain);
}

#[test]
fn html_preview_single_multi_page_profile_stroke_range_and_out_dir() {
    let font = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/font_assets/霞鹜文楷.ttf");
    let extract_payload = |html: &str| -> Value {
        let marker = r#"<script id="panache-plotter-data" type="application/json">"#;
        let start = html
            .find(marker)
            .expect("embedded plotter JSON script block")
            + marker.len();
        let end = html[start..].find("</script>").expect("script close") + start;
        serde_json::from_str(&html[start..end]).expect("valid embedded JSON")
    };
    let run_stdin = |args: &[&str], input: &str| -> String {
        let mut child = Command::new(BIN)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .as_mut()
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();
        let out = child.wait_with_output().unwrap();
        assert!(
            out.status.success(),
            "args={args:?} stderr={}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap()
    };

    // 1. Single-page HTML stroke count matches `--format json`, strictly offline CSP.
    let json_raw = run_stdin(
        &[
            "--font",
            font.to_str().unwrap(),
            "--width-mm",
            "100",
            "--seed",
            "7",
            "-f",
            "json",
        ],
        "你好\\textcolor{red}{世界}\n",
    );
    let json_doc: Value = serde_json::from_str(&json_raw).unwrap();
    let html_raw = run_stdin(
        &[
            "--font",
            font.to_str().unwrap(),
            "--width-mm",
            "100",
            "--seed",
            "7",
            "-f",
            "html",
        ],
        "你好\\textcolor{red}{世界}\n",
    );
    assert!(html_raw.contains("default-src 'none'"));
    assert!(!html_raw.contains("http://"));
    assert!(!html_raw.contains("https://"));
    let html_doc = extract_payload(&html_raw);
    assert_eq!(html_doc["plotter"], json_doc);
    assert_eq!(html_doc["viewer"]["pause_on_color"], false);
    assert!(html_doc["viewer"]["profile"].is_null());

    // 2. Multi-page `--all-pages --format html` embeds all pages cleanly.
    let multi_html = run_stdin(
        &[
            "--font",
            font.to_str().unwrap(),
            "--width-mm",
            "100",
            "--all-pages",
            "--seed",
            "7",
            "-f",
            "html",
        ],
        "第一页\n---\n第二页\n",
    );
    let multi_doc = extract_payload(&multi_html);
    assert_eq!(multi_doc["plotter"]["pages"].as_array().unwrap().len(), 2);
    assert_eq!(multi_doc["viewer"]["pages_meta"][0]["page_number"], 1);
    assert_eq!(multi_doc["viewer"]["pages_meta"][1]["page_number"], 2);

    // 3. `--profile klipper-pen --format html` inherits bed_mm, pause_on_color, and faster timing.
    let default_cal = Command::new(BIN)
        .args(["--calibration", "-f", "html"])
        .output()
        .unwrap();
    assert!(default_cal.status.success());
    let default_doc = extract_payload(&String::from_utf8(default_cal.stdout).unwrap());

    let klipper_cal = Command::new(BIN)
        .args(["--calibration", "--profile", "klipper-pen", "-f", "html"])
        .output()
        .unwrap();
    assert!(
        klipper_cal.status.success(),
        "{}",
        String::from_utf8_lossy(&klipper_cal.stderr)
    );
    let klipper_doc = extract_payload(&String::from_utf8(klipper_cal.stdout).unwrap());
    assert_eq!(klipper_doc["viewer"]["profile"], "klipper-pen");
    assert_eq!(
        klipper_doc["viewer"]["bed_mm"],
        serde_json::json!([220.0, 220.0])
    );
    assert_eq!(klipper_doc["viewer"]["pause_on_color"], true);
    let d_sec = default_doc["viewer"]["pages_meta"][0]["estimated_seconds"]
        .as_f64()
        .unwrap();
    let k_sec = klipper_doc["viewer"]["pages_meta"][0]["estimated_seconds"]
        .as_f64()
        .unwrap();
    assert!(
        k_sec < d_sec,
        "klipper-pen html estimate ({k_sec}s) should be faster than default ({d_sec}s)"
    );

    // 4. `--stroke-range 5..10 --format html` embeds slice metadata for resume locator offset.
    let sliced = Command::new(BIN)
        .args([
            "--calibration",
            "--profile",
            "klipper-pen",
            "--stroke-range",
            "5..10",
            "-f",
            "html",
        ])
        .output()
        .unwrap();
    assert!(
        sliced.status.success(),
        "{}",
        String::from_utf8_lossy(&sliced.stderr)
    );
    let sliced_doc = extract_payload(&String::from_utf8(sliced.stdout).unwrap());
    assert_eq!(
        sliced_doc["viewer"]["pages_meta"][0]["stroke_range"]["start"],
        5
    );
    assert_eq!(
        sliced_doc["viewer"]["pages_meta"][0]["stroke_range"]["end"],
        10
    );

    // 5. `--out-dir` writes `book.preview.html` + `manifest.json` (`format: "html"`).
    let out_dir =
        std::env::temp_dir().join(format!("panache-plot-html-outdir-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&out_dir);
    let batch = Command::new(BIN)
        .args([
            "--calibration",
            "--profile",
            "klipper-pen",
            "-f",
            "html",
            "--out-dir",
            out_dir.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        batch.status.success(),
        "{}",
        String::from_utf8_lossy(&batch.stderr)
    );
    assert!(out_dir.join("book.preview.html").exists());
    let manifest: Value =
        serde_json::from_slice(&std::fs::read(out_dir.join("manifest.json")).unwrap()).unwrap();
    assert_eq!(manifest["format"], "html");
    assert_eq!(manifest["profile"], "klipper-pen");
    assert_eq!(manifest["files"][0]["file"], "book.preview.html");

    // 6. `--pen-layers --format html` fails cleanly with exit code 2.
    let bad = Command::new(BIN)
        .args([
            "--calibration",
            "-f",
            "html",
            "--out-dir",
            out_dir.to_str().unwrap(),
            "--pen-layers",
        ])
        .output()
        .unwrap();
    assert_eq!(bad.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&bad.stderr).contains("--pen-layers"),
        "{}",
        String::from_utf8_lossy(&bad.stderr)
    );

    // 7. `--format html` with explicit `--z-feed` on servo profile keeps Z lift cleanly without conflict.
    let z_override = Command::new(BIN)
        .args([
            "--calibration",
            "--profile",
            "eleksdraw-servo",
            "-f",
            "html",
            "--z-feed",
            "900",
        ])
        .output()
        .unwrap();
    assert!(
        z_override.status.success(),
        "{}",
        String::from_utf8_lossy(&z_override.stderr)
    );

    // 8. Symmetric reverse override: Z profile + `--servo-dwell-ms` under `-f html` succeeds.
    let servo_override = Command::new(BIN)
        .args([
            "--calibration",
            "--profile",
            "writerstudio-z",
            "-f",
            "html",
            "--servo-dwell-ms",
            "100",
        ])
        .output()
        .unwrap();
    assert!(
        servo_override.status.success(),
        "{}",
        String::from_utf8_lossy(&servo_override.stderr)
    );

    // 9. `hp7475a` parity across HTML payload, `--inspect`, and `--out-dir` `manifest.json`
    //    (with and without `--no-pen-carousel`).
    let hp_html_on = run_stdin(
        &[
            "--font",
            font.to_str().unwrap(),
            "--profile",
            "hp7475a",
            "--seed",
            "7",
            "-f",
            "html",
        ],
        "黑\\textcolor{red}{红}黑\n",
    );
    let hp_doc_on = extract_payload(&hp_html_on);
    assert_eq!(hp_doc_on["viewer"]["pause_on_color"], true);
    let hp_inspect_on: Value = serde_json::from_str(&run_stdin(
        &[
            "--font",
            font.to_str().unwrap(),
            "--profile",
            "hp7475a",
            "--seed",
            "7",
            "-f",
            "html",
            "--inspect",
        ],
        "黑\\textcolor{red}{红}黑\n",
    ))
    .unwrap();
    assert_eq!(
        hp_doc_on["viewer"]["pages_meta"][0]["air_travel_mm"],
        hp_inspect_on["pages"][0]["air_travel_mm"]
    );
    assert_eq!(
        hp_doc_on["viewer"]["pages_meta"][0]["estimated_seconds"],
        hp_inspect_on["pages"][0]["estimated_seconds"]
    );

    let hp_dir =
        std::env::temp_dir().join(format!("panache-plot-hp7475a-html-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&hp_dir);
    let _ = run_stdin(
        &[
            "--font",
            font.to_str().unwrap(),
            "--profile",
            "hp7475a",
            "--seed",
            "7",
            "-f",
            "html",
            "--out-dir",
            hp_dir.to_str().unwrap(),
        ],
        "黑\\textcolor{red}{红}黑\n",
    );
    let hp_manifest: Value =
        serde_json::from_slice(&std::fs::read(hp_dir.join("manifest.json")).unwrap()).unwrap();
    assert_eq!(
        hp_doc_on["viewer"]["pages_meta"][0]["air_travel_mm"],
        hp_manifest["files"][0]["air_travel_mm"]
    );
    assert_eq!(
        hp_doc_on["viewer"]["pages_meta"][0]["estimated_seconds"],
        hp_manifest["files"][0]["estimated_seconds"]
    );
    let _ = std::fs::remove_dir_all(&hp_dir);

    let hp_html_off = run_stdin(
        &[
            "--font",
            font.to_str().unwrap(),
            "--profile",
            "hp7475a",
            "--no-pen-carousel",
            "--seed",
            "7",
            "-f",
            "html",
        ],
        "黑\\textcolor{red}{红}黑\n",
    );
    let hp_doc_off = extract_payload(&hp_html_off);
    assert_eq!(hp_doc_off["viewer"]["pause_on_color"], false);

    // 10. Literal `</script>` text inside input never breaks out of the embedded JSON script tag.
    let xss_html = run_stdin(
        &[
            "--font",
            font.to_str().unwrap(),
            "--width-mm",
            "100",
            "--seed",
            "7",
            "-f",
            "html",
        ],
        "安全测试</script><script>alert(1)</script>\n",
    );
    assert_eq!(xss_html.matches("</script>").count(), 2);
    let _ = extract_payload(&xss_html);
    let _ = std::fs::remove_dir_all(&out_dir);
}

#[test]
fn dxf_r12_export_layers_guides_subdivision_stroke_range_and_guards() {
    let font = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/font_assets/霞鹜文楷.ttf");
    let run_raw = |args: &[&str], input: Option<&str>| -> std::process::Output {
        let mut cmd = Command::new(BIN);
        cmd.args(args).stdout(Stdio::piped()).stderr(Stdio::piped());
        if input.is_some() {
            cmd.stdin(Stdio::piped());
        } else {
            cmd.stdin(Stdio::null());
        }
        let mut child = cmd.spawn().unwrap();
        if let Some(text) = input {
            child
                .stdin
                .as_mut()
                .unwrap()
                .write_all(text.as_bytes())
                .unwrap();
        }
        child.wait_with_output().unwrap()
    };
    let assert_r12_basic = |dxf: &str| -> (Vec<String>, usize, usize) {
        assert!(!dxf.contains("-0.0000"), "DXF must never contain -0.0000");
        assert!(dxf.contains("  9\n$ACADVER\n  1\nAC1009\n"));
        assert!(dxf.contains("  9\n$INSUNITS\n 70\n4\n"));
        assert!(dxf.contains("  9\n$MEASUREMENT\n 70\n1\n"));
        assert!(dxf.ends_with("  0\nEOF\n"));
        let lines: Vec<&str> = dxf.lines().collect();
        assert_eq!(lines.len() % 2, 0);
        let mut layers = Vec::new();
        let mut polylines = 0usize;
        let mut r12_lines = 0usize;
        let mut in_tables = false;
        let mut i = 0usize;
        while i < lines.len() {
            let code: i32 = lines[i].trim().parse().unwrap();
            let val = lines[i + 1];
            assert!(
                code != 100 && code != 5,
                "strict R12 must omit group code {code}"
            );
            if code == 0 && val == "SECTION" && i + 3 < lines.len() {
                in_tables = lines[i + 3] == "TABLES";
            } else if code == 0 && val == "ENDSEC" {
                in_tables = false;
            } else if in_tables && code == 0 && val == "LAYER" {
                let mut j = i + 2;
                while j < lines.len() && lines[j].trim() != "0" {
                    if lines[j].trim() == "2" {
                        layers.push(lines[j + 1].to_owned());
                    }
                    j += 2;
                }
            } else if code == 0 && val == "POLYLINE" {
                polylines += 1;
            } else if code == 0 && val == "LINE" {
                r12_lines += 1;
            }
            i += 2;
        }
        (layers, polylines, r12_lines)
    };

    // 1. Multi-color + --ruled + --dxf-guides + --max-segment-mm 1.5
    let out = run_raw(
        &[
            "--font",
            font.to_str().unwrap(),
            "-f",
            "dxf",
            "--paper",
            "a5",
            "--ruled",
            "--dxf-guides",
            "--max-segment-mm",
            "1.5",
            "--seed",
            "7",
        ],
        Some("黑\\textcolor{red}{红}\n"),
    );
    assert!(
        out.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&out.stderr)
    );
    let dxf = String::from_utf8(out.stdout).unwrap();
    let (layers, polys, r12_lines) = assert_r12_basic(&dxf);
    assert!(layers.contains(&"0".to_owned()));
    assert!(layers.contains(&"0_GUIDE".to_owned()));
    assert!(layers.iter().any(|l| l.starts_with("PEN_1_")));
    assert!(layers.iter().any(|l| l.starts_with("PEN_2_")));
    assert!(polys >= 4);
    assert_eq!(r12_lines, 0, "subdivided guides emit POLYLINE not LINE");

    // 2. Default calibration sheet without --dxf-guides omits 0_GUIDE.
    let cal_out = run_raw(
        &[
            "--calibration",
            "-f",
            "dxf",
            "--paper",
            "a5",
            "--origin",
            "top-left",
            "--stats",
        ],
        None,
    );
    assert!(cal_out.status.success());
    let cal_dxf = String::from_utf8(cal_out.stdout).unwrap();
    let (cal_layers, cal_polys, _) = assert_r12_basic(&cal_dxf);
    assert!(!cal_layers.contains(&"0_GUIDE".to_owned()));
    assert!(cal_polys >= 20);
    let cal_stderr = String::from_utf8(cal_out.stderr).unwrap();
    assert!(cal_stderr.contains("fiducial_a_mm="));

    // 3. --stroke-range selecting only red strokes retains PEN_2_<HEX> palette slot.
    let inspect_out = run_raw(
        &[
            "--font",
            font.to_str().unwrap(),
            "-f",
            "dxf",
            "--inspect",
            "--seed",
            "7",
        ],
        Some("黑\\textcolor{red}{红}\n"),
    );
    assert!(inspect_out.status.success());
    let inspect_json: Value = serde_json::from_slice(&inspect_out.stdout).unwrap();
    let total_strokes = inspect_json["totals"]["strokes"].as_u64().unwrap() as usize;
    let red_count = inspect_json["pens"][1]["strokes"].as_u64().unwrap() as usize;
    let red_hex = inspect_json["pens"][1]["color"]
        .as_str()
        .unwrap()
        .trim_start_matches('#')
        .to_ascii_uppercase();
    assert!(red_count > 0 && total_strokes > red_count);
    // Find a tail slice containing only the second pen color by scanning from end.
    let slice_start = total_strokes - red_count + 1;
    let slice_arg = format!("{slice_start}..");
    let sliced_out = run_raw(
        &[
            "--font",
            font.to_str().unwrap(),
            "-f",
            "dxf",
            "--stroke-range",
            &slice_arg,
            "--seed",
            "7",
        ],
        Some("黑\\textcolor{red}{红}\n"),
    );
    assert!(
        sliced_out.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&sliced_out.stderr)
    );
    let (sliced_layers, sliced_polys, _) =
        assert_r12_basic(&String::from_utf8(sliced_out.stdout).unwrap());
    assert!(
        sliced_layers.contains(&format!("PEN_2_{red_hex}")),
        "expected PEN_2_{red_hex} in {sliced_layers:?}"
    );
    assert!(
        !sliced_layers.iter().any(|l| l.starts_with("PEN_1_")),
        "red-only slice must not declare PEN_1_ layer: {sliced_layers:?}"
    );
    assert!(sliced_polys > 0);

    // 4. --out-dir --pen-layers exports separate single-pen .dxf files + manifest.json.
    let out_dir =
        std::env::temp_dir().join(format!("panache-plot-dxf-layers-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&out_dir);
    let dir_out = run_raw(
        &[
            "--font",
            font.to_str().unwrap(),
            "-f",
            "dxf",
            "--seed",
            "7",
            "--out-dir",
            out_dir.to_str().unwrap(),
            "--pen-layers",
        ],
        Some("黑\\textcolor{red}{红}\n"),
    );
    assert!(
        dir_out.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&dir_out.stderr)
    );
    let manifest: Value =
        serde_json::from_slice(&std::fs::read(out_dir.join("manifest.json")).unwrap()).unwrap();
    assert_eq!(manifest["format"], "dxf");
    assert_eq!(manifest["pen_layers"], true);
    let pen_files = manifest["files"][0]["pen_files"].as_array().unwrap();
    assert_eq!(pen_files.len(), 2);
    for pf in pen_files {
        let name = pf["file"].as_str().unwrap();
        assert!(name.ends_with(".dxf"));
        let content = std::fs::read_to_string(out_dir.join(name)).unwrap();
        assert_r12_basic(&content);
    }
    let _ = std::fs::remove_dir_all(&out_dir);

    // 5. Negative CLI guards.
    let bad_guides = run_raw(&["--calibration", "-f", "svg", "--dxf-guides"], None);
    assert_eq!(bad_guides.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&bad_guides.stderr).contains("--dxf-guides"));

    let bad_park = run_raw(&["--calibration", "-f", "dxf", "--park-mm", "0,10"], None);
    assert_eq!(bad_park.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&bad_park.stderr).contains("--park-mm"));

    let bad_all = run_raw(&["--calibration", "-f", "dxf", "--all-pages"], None);
    assert_eq!(bad_all.status.code(), Some(2));

    let bad_bed = run_raw(&["--calibration", "-f", "dxf", "--bed-mm", "20,20"], None);
    assert_eq!(bad_bed.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&bad_bed.stderr).contains("DXF 墨迹包围盒"));

    // 6. --profile override inherits origin/bed_mm cleanly without leaking G-code flags.
    let prof_out = run_raw(
        &[
            "--profile",
            "corexy-marlin",
            "-f",
            "dxf",
            "--calibration",
            "--paper",
            "a5",
        ],
        None,
    );
    assert!(
        prof_out.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&prof_out.stderr)
    );
    assert_r12_basic(&String::from_utf8(prof_out.stdout).unwrap());

    // 7. --two-point-align rotates/shifts DXF entities cleanly end-to-end.
    let align_out = run_raw(
        &[
            "--calibration",
            "-f",
            "dxf",
            "--paper",
            "a5",
            "--dxf-guides",
            "--two-point-align",
            "11.840,198.160,136.160,11.840,51.840,208.160,176.160,21.840",
            "--bed-mm",
            "200,260",
        ],
        None,
    );
    assert!(
        align_out.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&align_out.stderr)
    );
    let (align_layers, align_polys, _) =
        assert_r12_basic(&String::from_utf8(align_out.stdout).unwrap());
    assert!(align_layers.contains(&"0_GUIDE".to_owned()));
    assert!(align_polys >= 20);
}

#[test]
fn text_mode_latex_escapes_match_unescaped_stroke_count_and_compile_tikz() {
    let font = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/font_assets/霞鹜文楷.ttf");
    let run_json = |input: &str, extra_args: &[&str]| -> serde_json::Value {
        let mut cmd = Command::new(BIN);
        cmd.args([
            "--font",
            font.to_str().unwrap(),
            "-f",
            "json",
            "--paper",
            "a5",
            "--seed",
            "7",
        ])
        .args(extra_args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
        let mut child = cmd.spawn().unwrap();
        child
            .stdin
            .as_mut()
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();
        let out = child.wait_with_output().unwrap();
        assert!(
            out.status.success(),
            "stderr={}",
            String::from_utf8_lossy(&out.stderr)
        );
        serde_json::from_slice(&out.stdout).unwrap()
    };
    let total_strokes = |v: &serde_json::Value| -> usize {
        v["pages"][0]["blocks"]
            .as_array()
            .unwrap()
            .iter()
            .map(|b| b["strokes"].as_array().unwrap().len())
            .sum()
    };

    // Escaped prose + wrappers + math `\text` must match clean `--raw` output identically.
    let esc_j = run_json(
        "正文：\\textbf{重点} PEN\\_3 98.5\\% CAD \\& CAM \\#1 \\{a, b\\}\n数学：$x_{\\text{max\\_1}}$\n",
        &[],
    );
    let raw_j = run_json(
        "正文：重点 PEN_3 98.5% CAD & CAM #1 {a, b}\n数学：x_{max_1}\n",
        &["--raw"],
    );
    assert_eq!(total_strokes(&esc_j), total_strokes(&raw_j));
    assert_eq!(
        esc_j["pages"][0]["stats"]["pen_down_mm"],
        raw_j["pages"][0]["stats"]["pen_down_mm"]
    );

    // Compiled tikzpicture with escaped `{PEN\_3 (98\%)}` emits native vector diagram strokes,
    // whereas bare unescaped `{PEN_3}` is rejected to raw TeX fallback (0 native strokes).
    let escaped_tikz = concat!(
        "$$\n",
        "\\begin{tikzpicture}[scale=1.5]\n",
        "\\node (a) at (0,0) {$q_0$};\n",
        "\\node (b) at (2.4,0) {PEN\\_3 (98\\%)};\n",
        "\\draw[->] (a) edge node[above] {ok} (b);\n",
        "\\end{tikzpicture}\n",
        "$$\n",
    );
    let bare_tikz = concat!(
        "$$\n",
        "\\begin{tikzpicture}[scale=1.5]\n",
        "\\node (a) at (0,0) {$q_0$};\n",
        "\\node (b) at (2.4,0) {PEN_3};\n",
        "\\draw[->] (a) edge node[above] {ok} (b);\n",
        "\\end{tikzpicture}\n",
        "$$\n",
    );
    let esc_tikz_j = run_json(escaped_tikz, &[]);
    let bare_tikz_j = run_json(bare_tikz, &[]);
    let esc_native = esc_tikz_j["pages"][0]["stats"]["native_strokes"]
        .as_u64()
        .unwrap();
    let bare_native = bare_tikz_j["pages"][0]["stats"]["native_strokes"]
        .as_u64()
        .unwrap();
    assert!(
        esc_native >= 2,
        "expected compiled tikzpicture native strokes >= 2, got {esc_native}"
    );
    assert_eq!(
        bare_native, 0,
        "expected bare unescaped PEN_3 tikzpicture to fall back with 0 native strokes, got {bare_native}"
    );
    assert!(
        bare_tikz_j["pages"][0]["blocks"].as_array().unwrap().len()
            > esc_tikz_j["pages"][0]["blocks"].as_array().unwrap().len(),
        "raw TeX fallback should produce more text blocks than compiled diagram"
    );
}

#[test]
fn squared_grid_manuscript_cli_aligns_cells_indent_and_guides() {
    let bin = env!("CARGO_BIN_EXE_panache-plot");
    let font = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/font_assets/霞鹜文楷.ttf");
    let sample = "春眠不觉晓\n处处闻啼鸟";

    let run = |extra: &[&str], input: &str| {
        let mut child = Command::new(bin)
            .args([
                "--font",
                font.to_str().unwrap(),
                "--paper",
                "a5",
                "--seed",
                "42",
            ])
            .args(extra)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn panache-plot");
        child
            .stdin
            .as_mut()
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();
        child.wait_with_output().unwrap()
    };

    // 1. Conflicting flags exit 2 with empty stdout.
    for bad in [
        &["--grid", "--font-size-mm", "6"][..],
        &["--grid", "--line-spacing-mm", "12"][..],
        &["--grid", "--font-size", "40"][..],
        &["--grid-cell-mm", "1.0"][..],
        &["--grid-cell-mm", "60"][..],
        &["--grid", "--margin-mm", "75"][..],
    ] {
        let out = run(bad, sample);
        assert_eq!(out.status.code(), Some(2), "expected exit 2 for {bad:?}");
        assert!(out.stdout.is_empty(), "stdout must stay empty for {bad:?}");
    }

    // 2. JSON with `--grid --grid-cell-mm 8 --margin-mm 14 --first-line-indent`.
    let base_flags = [
        "--grid",
        "--grid-cell-mm",
        "8",
        "--margin-mm",
        "14",
        "--first-line-indent",
    ];
    let j_out = run(&[base_flags.as_slice(), &["-f", "json"]].concat(), sample);
    assert!(
        j_out.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&j_out.stderr)
    );
    let doc: serde_json::Value = serde_json::from_slice(&j_out.stdout).unwrap();
    let pg = &doc["pages"][0];
    let guide = &pg["guide"];
    assert_eq!(guide["style"], "grid");
    assert_eq!(guide["reference_only"], true);
    assert!((guide["line_spacing_mm"].as_f64().unwrap() - 8.0).abs() <= 0.1);
    let ys: Vec<f64> = guide["ruling_y_mm"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_f64().unwrap())
        .collect();
    let xs: Vec<f64> = guide["ruling_x_mm"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_f64().unwrap())
        .collect();
    // A5 (148 x 210 mm), margin 14 mm -> usable width 120 mm -> 15 cols (16 lines), usable height 182 mm -> 22 rows (23 lines).
    assert_eq!(xs.len(), 16, "unexpected grid columns: {xs:?}");
    assert!(ys.len() >= 22, "unexpected grid rows: {ys:?}");
    assert!((xs[0] - 14.0).abs() <= 0.15);
    assert!((ys[0] - 14.0).abs() <= 0.15);
    assert!((xs[1] - xs[0] - 8.0).abs() <= 0.1);

    // First-line indent shifts start of paragraph 1 into column 2 (`>= xs[2] - 1.5 mm`, ~30 mm).
    let no_indent_out = run(
        &[
            "--grid",
            "--grid-cell-mm",
            "8",
            "--margin-mm",
            "14",
            "-f",
            "json",
        ],
        sample,
    );
    assert!(no_indent_out.status.success());
    let no_doc: serde_json::Value = serde_json::from_slice(&no_indent_out.stdout).unwrap();
    let min_x = |d: &serde_json::Value| {
        d["pages"][0]["blocks"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|b| b["strokes"].as_array().unwrap().iter())
            .flat_map(|s| s["pts"].as_array().unwrap().iter())
            .map(|p| p[0].as_f64().unwrap())
            .fold(f64::INFINITY, f64::min)
    };
    let ind_min_x = min_x(&doc);
    let plain_min_x = min_x(&no_doc);
    assert!(
        (ind_min_x - plain_min_x - 16.0).abs() <= 2.5,
        "expected ~16 mm (+2 cell) indent shift, got ind={ind_min_x:.2} plain={plain_min_x:.2}"
    );

    // 3. `--inspect` exposes `style: "grid"`, `first_column_x_mm`, `column_count`, and `cell_count`.
    let insp_out = run(&[base_flags.as_slice(), &["--inspect"]].concat(), sample);
    assert!(insp_out.status.success());
    let insp: serde_json::Value = serde_json::from_slice(&insp_out.stdout).unwrap();
    let rm = &insp["pages"][0]["ruling_mm"];
    assert_eq!(rm["style"], "grid");
    assert_eq!(rm["column_count"], 16);
    assert_eq!(
        rm["cell_count"],
        (rm["line_count"].as_u64().unwrap() - 1) * 15
    );

    // 4. SVG `%0-guide` emits both horizontal and vertical segments inside `#panache-ruling-guide`.
    let svg_out = run(
        &[
            base_flags.as_slice(),
            &["-f", "svg", "--svg-grouping", "axidraw"],
        ]
        .concat(),
        sample,
    );
    assert!(svg_out.status.success());
    let svg = String::from_utf8(svg_out.stdout).unwrap();
    let guide_line = svg
        .lines()
        .find(|l| l.contains(r#"id="panache-ruling-guide""#))
        .expect("SVG #panache-ruling-guide");
    assert_eq!(
        guide_line.matches('M').count(),
        ys.len() + xs.len(),
        "expected horizontal + vertical guide segments in SVG"
    );

    // 5. DXF `--dxf-guides` emits horizontal + vertical LINE entities on `0_GUIDE`.
    let dxf_out = run(
        &[base_flags.as_slice(), &["-f", "dxf", "--dxf-guides"]].concat(),
        sample,
    );
    assert!(dxf_out.status.success());
    let dxf = String::from_utf8(dxf_out.stdout).unwrap();
    let guide_lines_cnt = dxf
        .lines()
        .collect::<Vec<_>>()
        .windows(3)
        .filter(|w| w[0].trim() == "LINE" && w[1].trim() == "8" && w[2].trim() == "0_GUIDE")
        .count();
    assert_eq!(guide_lines_cnt, ys.len() + xs.len());

    // 6. HTML preview embeds `ruling_x_mm` and `.wsproj` keeps `guide.style == "lines"` (WriterStudio 0.4.5 safe).
    let html_out = run(&[base_flags.as_slice(), &["-f", "html"]].concat(), sample);
    assert!(html_out.status.success());
    let html = String::from_utf8(html_out.stdout).unwrap();
    assert!(html.contains("\"ruling_x_mm\""));
    assert!(html.contains("\"style\":\"grid\""));

    let ws_out = run(&[base_flags.as_slice(), &["-f", "wsproj"]].concat(), sample);
    assert!(ws_out.status.success());
    let ws: serde_json::Value = serde_json::from_slice(&ws_out.stdout).unwrap();
    assert_eq!(ws["doc"]["page"]["guide"]["style"], "lines");

    // 7. Audit regressions: `--grid --calibration` rejected (exit 2) and `--grid --first-line-y-mm 20`
    //    aligns `ruling_y_mm[0]` literally to `20.0 mm` (no extra `- cell_mm` shift).
    let cal_grid = Command::new(bin)
        .args(["--calibration", "--grid", "-f", "json"])
        .output()
        .expect("run --calibration --grid");
    assert_eq!(cal_grid.status.code(), Some(2));
    assert!(cal_grid.stdout.is_empty());

    let fy_out = run(
        &[
            "--grid",
            "--grid-cell-mm",
            "8",
            "--margin-mm",
            "14",
            "--first-line-y-mm",
            "20",
            "--inspect",
        ],
        sample,
    );
    assert!(fy_out.status.success());
    let fy: serde_json::Value = serde_json::from_slice(&fy_out.stdout).unwrap();
    let fy0 = fy["pages"][0]["ruling_mm"]["first_line_y_mm"]
        .as_f64()
        .unwrap();
    assert!(
        (fy0 - 20.0).abs() <= 0.15,
        "expected --grid --first-line-y-mm 20 -> ~20.0 mm, got {fy0}"
    );
}
