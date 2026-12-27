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
