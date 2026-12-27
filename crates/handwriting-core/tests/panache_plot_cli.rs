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
fn invalid_cli_arguments_return_exit_code_2_and_empty_stdout() {
    for args in [
        vec!["--no-such-flag"],
        vec!["--format", "json"],
        vec!["--calibration", "--page", "2"],
        vec!["--calibration", "--all-pages"],
        vec!["--font", "dummy.ttf", "--format", "gcode", "--all-pages"],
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
