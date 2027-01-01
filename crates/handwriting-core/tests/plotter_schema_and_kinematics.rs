//! Contract validation for `docs/schemas/panache-plotter.v1.schema.json` and
//! offline pipeline verification for `examples/plotter/plotter_json_to_kinematics.py`.
use handwriting_core::{
    Cancellation, FontBook, Limits, Parameters, RenderRequest,
    writerstudio::{self, Options},
};
use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("repo root")
}

fn load_schema() -> Value {
    let path = repo_root().join("docs/schemas/panache-plotter.v1.schema.json");
    let raw = fs::read_to_string(path).expect("read panache-plotter v1 schema");
    serde_json::from_str(&raw).expect("parse schema JSON")
}

fn resolve_ref<'a>(root: &'a Value, ref_str: &str) -> &'a Value {
    let pointer = ref_str
        .strip_prefix('#')
        .expect("only local JSON pointer refs supported");
    root.pointer(pointer)
        .unwrap_or_else(|| panic!("unresolved $ref: {ref_str}"))
}

fn match_simple_pattern(value: &str, pattern: &str) -> bool {
    match pattern {
        "^#[0-9a-f]{6}$" => {
            let b = value.as_bytes();
            b.len() == 7
                && b[0] == b'#'
                && b[1..]
                    .iter()
                    .all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f'))
        }
        "^panache(-[1-9][0-9]*)?$" => {
            value == "panache"
                || value.strip_prefix("panache-").is_some_and(|rest| {
                    !rest.is_empty()
                        && rest.as_bytes()[0].is_ascii_digit()
                        && rest.as_bytes()[0] != b'0'
                        && rest.bytes().all(|c| c.is_ascii_digit())
                })
        }
        "^Panache( [1-9][0-9]*)?$" => {
            value == "Panache"
                || value.strip_prefix("Panache ").is_some_and(|rest| {
                    !rest.is_empty()
                        && rest.as_bytes()[0].is_ascii_digit()
                        && rest.as_bytes()[0] != b'0'
                        && rest.bytes().all(|c| c.is_ascii_digit())
                })
        }
        _ => panic!("unsupported pattern in validator: {pattern}"),
    }
}

fn validate(root: &Value, schema: &Value, val: &Value, path: &str) -> Result<(), String> {
    if let Some(r) = schema.get("$ref").and_then(Value::as_str) {
        return validate(root, resolve_ref(root, r), val, path);
    }
    if let Some(c) = schema.get("const")
        && val != c
    {
        return Err(format!("{path}: expected const {c}, got {val}"));
    }
    if let Some(en) = schema.get("enum").and_then(Value::as_array)
        && !en.contains(val)
    {
        return Err(format!("{path}: value {val} not in enum {en:?}"));
    }
    if let Some(ty) = schema.get("type").and_then(Value::as_str) {
        let ok = match ty {
            "object" => val.is_object(),
            "array" => val.is_array(),
            "string" => val.is_string(),
            "boolean" => val.is_boolean(),
            "integer" => val.as_i64().is_some() || val.as_u64().is_some(),
            "number" => val.is_number(),
            other => panic!("unsupported JSON Schema type: {other}"),
        };
        if !ok {
            return Err(format!("{path}: expected type {ty}, got {val}"));
        }
    }
    if let Some(num) = val.as_f64() {
        if let Some(min) = schema.get("minimum").and_then(Value::as_f64)
            && num < min
        {
            return Err(format!("{path}: {num} < minimum {min}"));
        }
        if let Some(max) = schema.get("maximum").and_then(Value::as_f64)
            && num > max
        {
            return Err(format!("{path}: {num} > maximum {max}"));
        }
    }
    if let Some(s) = val.as_str() {
        if let Some(min_l) = schema.get("minLength").and_then(Value::as_u64)
            && (s.chars().count() as u64) < min_l
        {
            return Err(format!("{path}: string length < {min_l}"));
        }
        if let Some(max_l) = schema.get("maxLength").and_then(Value::as_u64)
            && (s.chars().count() as u64) > max_l
        {
            return Err(format!("{path}: string length > {max_l}"));
        }
        if let Some(pat) = schema.get("pattern").and_then(Value::as_str)
            && !match_simple_pattern(s, pat)
        {
            return Err(format!("{path}: {s:?} does not match pattern {pat:?}"));
        }
    }
    if let Some(arr) = val.as_array() {
        if let Some(min_i) = schema.get("minItems").and_then(Value::as_u64)
            && (arr.len() as u64) < min_i
        {
            return Err(format!(
                "{path}: array len {} < minItems {min_i}",
                arr.len()
            ));
        }
        if let Some(max_i) = schema.get("maxItems").and_then(Value::as_u64)
            && (arr.len() as u64) > max_i
        {
            return Err(format!(
                "{path}: array len {} > maxItems {max_i}",
                arr.len()
            ));
        }
        if let Some(item_schema) = schema.get("items") {
            for (i, item) in arr.iter().enumerate() {
                validate(root, item_schema, item, &format!("{path}[{i}]"))?;
            }
        }
    }
    if let Some(obj) = val.as_object() {
        if let Some(req) = schema.get("required").and_then(Value::as_array) {
            for k in req.iter().filter_map(Value::as_str) {
                if !obj.contains_key(k) {
                    return Err(format!("{path}: missing required key {k:?}"));
                }
            }
        }
        let props = schema.get("properties").and_then(Value::as_object);
        let deny_extra = schema.get("additionalProperties").and_then(Value::as_bool) == Some(false);
        for (k, v) in obj {
            if let Some(p_schema) = props.and_then(|m| m.get(k)) {
                validate(root, p_schema, v, &format!("{path}.{k}"))?;
            } else if deny_extra {
                return Err(format!("{path}: unexpected additional property {k:?}"));
            }
        }
    }
    Ok(())
}

fn assert_stroke_invariants(doc: &Value) {
    let mut pen_ids = BTreeSet::new();
    for page in doc["pages"].as_array().unwrap() {
        pen_ids.clear();
        for pen in page["pens"].as_array().unwrap() {
            pen_ids.insert(pen["index"].as_u64().unwrap());
        }
        for blk in page["blocks"].as_array().unwrap() {
            for st in blk["strokes"].as_array().unwrap() {
                let pts = st["pts"].as_array().unwrap();
                let press = st["pressure"].as_array().unwrap();
                assert_eq!(pts.len(), press.len(), "pts and pressure length must match");
                if let Some(ws) = st.get("widths_mm") {
                    assert_eq!(
                        st["kind"], "centerline",
                        "widths_mm must only appear on centerline strokes"
                    );
                    assert_eq!(
                        pts.len(),
                        ws.as_array().unwrap().len(),
                        "pts and widths_mm length must match"
                    );
                }
                assert!(pen_ids.contains(&st["pen_index"].as_u64().unwrap()));
            }
        }
    }
}

fn find_python() -> String {
    for bin in ["python3", "python"] {
        if Command::new(bin)
            .arg("--version")
            .output()
            .is_ok_and(|o| o.status.success())
        {
            return bin.into();
        }
    }
    panic!("python3 or python is required to run kinematics kit integration test");
}

#[test]
fn exported_plotter_json_matches_schema_and_drives_python_kinematics_kit() {
    let schema = load_schema();
    let cancel = Cancellation::default();
    let font_dir = repo_root().join("assets/font_assets");
    let primary = fs::read(font_dir.join("李国夫手写体.ttf")).unwrap();
    let fallback = fs::read(font_dir.join("霞鹜文楷.ttf")).unwrap();
    let req = RenderRequest {
        text: "实验记录：伏安法\n解：R = U / I = 10.0 Ω\n\n⟦ 次数 | U(V) | I(A) ; ── ; 1 | 2.0 | 0.2 ; 2 | 4.0 | 0.4 ⟧"
            .into(),
        fonts: FontBook::new(&primary, &[fallback]).unwrap(),
        params: Parameters {
            width: Some(1480),
            height: Some(2100),
            font_size: 48.0,
            line_spacing: 90.0,
            left_margin: 80.0,
            top_margin: 110.0,
            right_margin: 80.0,
            bottom_margin: 90.0,
            seed: 42,
            preview: false,
            ..Parameters::default()
        },
        limits: Limits::default(),
        background: None,
        extra_backgrounds: vec![],
    };

    // 1. Standard unsubdivided & SCARA-subdivided exports.
    let book = writerstudio::generate(
        &req,
        serde_json::from_value::<Options>(json!({
            "width_mm": 148.0,
            "pen_mm": 0.35,
            "mode": "hybrid",
            "compensation": "off",
            "page": 1
        }))
        .unwrap(),
        &cancel,
        |_| Ok(()),
    )
    .unwrap();
    let mut raw_buf = Vec::new();
    let mut sub_buf = Vec::new();
    book.write_plotter_json(&mut raw_buf, &cancel).unwrap();
    book.write_plotter_json_with_max_segment(Some(0.8), &mut sub_buf, &cancel)
        .unwrap();
    let raw_doc: Value = serde_json::from_slice(&raw_buf).unwrap();
    let sub_doc: Value = serde_json::from_slice(&sub_buf).unwrap();
    validate(&schema, &schema, &raw_doc, "$").unwrap();
    validate(&schema, &schema, &sub_doc, "$").unwrap();
    assert_stroke_invariants(&raw_doc);
    assert_stroke_invariants(&sub_doc);

    // 2. Low-level write_single (omits mode/compensation) & calibration sheet.
    let mut single_buf = Vec::new();
    book.pages()[0]
        .write_plotter_json(0.35, &mut single_buf)
        .unwrap();
    let single_doc: Value = serde_json::from_slice(&single_buf).unwrap();
    validate(&schema, &schema, &single_doc, "$").unwrap();
    assert!(single_doc.get("mode").is_none());
    assert_stroke_invariants(&single_doc);

    let cal = writerstudio::calibration_book(writerstudio::CalibrationSpec {
        width_mm: 148.0,
        height_mm: 210.0,
        pen_mm: 0.35,
    })
    .unwrap();
    let mut cal_buf = Vec::new();
    cal.write_plotter_json(&mut cal_buf, &cancel).unwrap();
    let cal_doc: Value = serde_json::from_slice(&cal_buf).unwrap();
    validate(&schema, &schema, &cal_doc, "$").unwrap();
    assert_stroke_invariants(&cal_doc);

    // 3. Schema negative cases (root and inner objects/regex/constants).
    let mut bad_extra = raw_doc.clone();
    bad_extra["extra_field"] = json!(1);
    assert!(validate(&schema, &schema, &bad_extra, "$").is_err());
    let mut bad_origin = raw_doc.clone();
    bad_origin["origin"] = json!("bottom_left");
    assert!(validate(&schema, &schema, &bad_origin, "$").is_err());
    let mut bad_pts = raw_doc.clone();
    bad_pts["pages"][0]["blocks"][0]["strokes"][0]["pts"] = json!([[1.0, 2.0]]);
    assert!(validate(&schema, &schema, &bad_pts, "$").is_err());
    let mut bad_hex = raw_doc.clone();
    bad_hex["pages"][0]["pens"][0]["color"] = json!("#AABBCC");
    assert!(validate(&schema, &schema, &bad_hex, "$").is_err());
    let mut bad_ref_only = raw_doc.clone();
    bad_ref_only["pages"][0]["guide"]["reference_only"] = json!(false);
    assert!(validate(&schema, &schema, &bad_ref_only, "$").is_err());
    let mut bad_inner_extra = raw_doc.clone();
    bad_inner_extra["pages"][0]["blocks"][0]["strokes"][0]["extra"] = json!(true);
    assert!(validate(&schema, &schema, &bad_inner_extra, "$").is_err());

    // 4. Exercise Python kinematics kit offline on real exported JSON.
    let tmp = tempfile::tempdir().unwrap();
    let raw_path = tmp.path().join("raw.plotter.json");
    let sub_path = tmp.path().join("sub.plotter.json");
    fs::write(&raw_path, &raw_buf).unwrap();
    fs::write(&sub_path, &sub_buf).unwrap();
    let script = repo_root().join("examples/plotter/plotter_json_to_kinematics.py");
    let py = find_python();

    let run_py = |args: &[&str]| {
        Command::new(&py)
            .env("PYTHONUTF8", "1")
            .env("PYTHONIOENCODING", "utf-8")
            .arg(&script)
            .args(args)
            .output()
            .expect("run python kinematics kit")
    };
    let run_py_stdin = |args: &[&str], stdin_bytes: &[u8]| {
        let mut child = Command::new(&py)
            .env("PYTHONUTF8", "1")
            .env("PYTHONIOENCODING", "utf-8")
            .arg(&script)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn python kinematics kit");
        child
            .stdin
            .as_mut()
            .unwrap()
            .write_all(stdin_bytes)
            .unwrap();
        child.wait_with_output().unwrap()
    };

    let corexy_jsonl = run_py(&[
        raw_path.to_str().unwrap(),
        "--kinematics",
        "corexy",
        "--steps-per-mm",
        "80",
        "--output-format",
        "jsonl",
    ]);
    assert!(corexy_jsonl.status.success(), "{corexy_jsonl:?}");
    let lines: Vec<Value> = String::from_utf8(corexy_jsonl.stdout)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert!(!lines.is_empty());
    for row in lines.iter().take(32) {
        let x = row["x_mm"].as_f64().unwrap();
        let y = row["y_mm"].as_f64().unwrap();
        let a = row["a_mm"].as_f64().unwrap();
        let b = row["b_mm"].as_f64().unwrap();
        assert!((a - (x + y)).abs() < 1e-3);
        assert!((b - (x - y)).abs() < 1e-3);
    }

    // Stdin pipe (`-`) & CSV output.
    let corexy_stdin = run_py_stdin(
        &["-", "--kinematics", "corexy", "--output-format", "csv"],
        &raw_buf,
    );
    assert!(corexy_stdin.status.success(), "{corexy_stdin:?}");
    assert!(
        String::from_utf8(corexy_stdin.stdout)
            .unwrap()
            .starts_with("block_id,")
    );

    let scara_raw = run_py(&[
        raw_path.to_str().unwrap(),
        "--kinematics",
        "scara",
        "--output-format",
        "summary",
    ]);
    let scara_sub = run_py(&[
        sub_path.to_str().unwrap(),
        "--kinematics",
        "scara",
        "--output-format",
        "summary",
    ]);
    let scara_up = run_py(&[
        sub_path.to_str().unwrap(),
        "--kinematics",
        "scara",
        "--elbow",
        "up",
        "--output-format",
        "summary",
    ]);
    assert!(scara_raw.status.success(), "{scara_raw:?}");
    assert!(scara_sub.status.success(), "{scara_sub:?}");
    assert!(scara_up.status.success(), "{scara_up:?}");
    let raw_sum: Value = serde_json::from_slice(&scara_raw.stdout).unwrap();
    let sub_sum: Value = serde_json::from_slice(&scara_sub.stdout).unwrap();
    let up_sum: Value = serde_json::from_slice(&scara_up.stdout).unwrap();
    assert!(raw_sum["max_fk_error_mm"].as_f64().unwrap() < 1e-9);
    assert!(sub_sum["max_fk_error_mm"].as_f64().unwrap() < 1e-9);
    assert!(up_sum["max_fk_error_mm"].as_f64().unwrap() < 1e-9);
    assert_eq!(up_sum["elbow"], "up");
    assert!(
        sub_sum["worst_segment_mm"].as_f64().unwrap() <= 0.8 + 1e-2,
        "subdivided segment exceeded max_segment_mm: {sub_sum}"
    );
    assert!(
        sub_sum["max_chord_error_mm"].as_f64().unwrap()
            < raw_sum["max_chord_error_mm"].as_f64().unwrap(),
        "subdivision must reduce SCARA chord error: sub={sub_sum} vs raw={raw_sum}"
    );

    // Negative CLI contract & I/O checks (must exit 2 cleanly without tracebacks).
    let oob = run_py(&[
        raw_path.to_str().unwrap(),
        "--kinematics",
        "scara",
        "--offset-mm",
        "500,500",
    ]);
    assert_eq!(oob.status.code(), Some(2), "out-of-reach must exit with 2");

    let missing_page = run_py(&[
        raw_path.to_str().unwrap(),
        "--kinematics",
        "corexy",
        "--page",
        "99",
    ]);
    assert_eq!(missing_page.status.code(), Some(2));

    let missing_file = run_py(&[
        tmp.path().join("does-not-exist.json").to_str().unwrap(),
        "--kinematics",
        "corexy",
    ]);
    assert_eq!(missing_file.status.code(), Some(2));

    let mut float_ver = raw_doc.clone();
    float_ver["version"] = json!(1.0);
    assert_eq!(
        run_py_stdin(
            &["-", "--kinematics", "corexy"],
            float_ver.to_string().as_bytes()
        )
        .status
        .code(),
        Some(2)
    );
    assert_eq!(
        run_py_stdin(
            &["-", "--kinematics", "corexy"],
            br#"{"version":1,"version":1}"#
        )
        .status
        .code(),
        Some(2)
    );
    let nan_payload = raw_doc
        .to_string()
        .replacen("\"pen_mm\":", "\"__dummy\":NaN,\"pen_mm\":", 1);
    assert_eq!(
        run_py_stdin(&["-", "--kinematics", "corexy"], nan_payload.as_bytes())
            .status
            .code(),
        Some(2)
    );
    let mut bad_press = raw_doc.clone();
    bad_press["pages"][0]["blocks"][0]["strokes"][0]["pressure"] = json!([0.5]);
    assert_eq!(
        run_py_stdin(
            &["-", "--kinematics", "corexy"],
            bad_press.to_string().as_bytes()
        )
        .status
        .code(),
        Some(2)
    );
    let mut bad_pen_idx = raw_doc.clone();
    bad_pen_idx["pages"][0]["blocks"][0]["strokes"][0]["pen_index"] = json!(99);
    assert_eq!(
        run_py_stdin(
            &["-", "--kinematics", "corexy"],
            bad_pen_idx.to_string().as_bytes()
        )
        .status
        .code(),
        Some(2)
    );

    // 5. Polargraph (V-plotter) IK/FK, cord-tension range, chord sag reduction & bounds checks.
    let pg_raw = run_py(&[
        raw_path.to_str().unwrap(),
        "--kinematics",
        "polargraph",
        "--output-format",
        "summary",
    ]);
    let pg_sub = run_py(&[
        sub_path.to_str().unwrap(),
        "--kinematics",
        "polargraph",
        "--output-format",
        "summary",
    ]);
    let pg_jsonl = run_py(&[
        raw_path.to_str().unwrap(),
        "--kinematics",
        "polargraph",
        "--output-format",
        "jsonl",
    ]);
    let pg_csv = run_py_stdin(
        &["-", "--kinematics", "polargraph", "--output-format", "csv"],
        &raw_buf,
    );
    assert!(pg_raw.status.success(), "{pg_raw:?}");
    assert!(pg_sub.status.success(), "{pg_sub:?}");
    assert!(pg_jsonl.status.success(), "{pg_jsonl:?}");
    assert!(pg_csv.status.success(), "{pg_csv:?}");
    assert!(
        String::from_utf8(pg_csv.stdout)
            .unwrap()
            .starts_with("block_id,")
    );
    let pg_raw_sum: Value = serde_json::from_slice(&pg_raw.stdout).unwrap();
    let pg_sub_sum: Value = serde_json::from_slice(&pg_sub.stdout).unwrap();
    assert_eq!(pg_raw_sum["frame"], "top_beam_down");
    assert!(pg_raw_sum["max_fk_error_mm"].as_f64().unwrap() < 1e-9);
    assert!(pg_sub_sum["max_fk_error_mm"].as_f64().unwrap() < 1e-9);
    assert!(
        pg_sub_sum["max_chord_error_mm"].as_f64().unwrap()
            < pg_raw_sum["max_chord_error_mm"].as_f64().unwrap(),
        "subdivision must reduce polargraph chord sag: sub={pg_sub_sum} vs raw={pg_raw_sum}"
    );
    let t_rng = pg_raw_sum["tension_ratio_range"].as_array().unwrap();
    let (t_min, t_max) = (t_rng[0].as_f64().unwrap(), t_rng[1].as_f64().unwrap());
    assert!(
        0.2 < t_min && t_min <= t_max && t_max < 2.5,
        "unexpected polargraph tension range: {pg_raw_sum}"
    );
    let pg_span = pg_raw_sum["motor_span_mm"].as_f64().unwrap();
    for line in String::from_utf8(pg_jsonl.stdout).unwrap().lines().take(32) {
        let row: Value = serde_json::from_str(line).unwrap();
        let x = row["x_mm"].as_f64().unwrap();
        let y = row["y_mm"].as_f64().unwrap();
        let ll = row["left_mm"].as_f64().unwrap();
        let lr = row["right_mm"].as_f64().unwrap();
        let tl = row["left_tension_ratio"].as_f64().unwrap();
        let tr = row["right_tension_ratio"].as_f64().unwrap();
        assert!((ll - x.hypot(y)).abs() < 1e-3);
        assert!((lr - (pg_span - x).hypot(y)).abs() < 1e-3);
        // Unit-weight static equilibrium: horizontal cancels, vertical sums to 1.
        let fx = tr * ((pg_span - x) / lr) - tl * (x / ll);
        let fy = tl * (y / ll) + tr * (y / lr);
        assert!(fx.abs() < 2e-3, "horizontal tension imbalance: {fx}");
        assert!((fy - 1.0).abs() < 2e-3, "vertical tension imbalance: {fy}");
    }
    for bad_off in ["-50,10", "10,-20", "1e200,10"] {
        let off_arg = format!("--offset-mm={bad_off}");
        let pg_oob = run_py(&[
            raw_path.to_str().unwrap(),
            "--kinematics",
            "polargraph",
            &off_arg,
        ]);
        assert_eq!(
            pg_oob.status.code(),
            Some(2),
            "polargraph out-of-bounds offset {bad_off} must exit with 2"
        );
        let pg_err = String::from_utf8_lossy(&pg_oob.stderr);
        assert!(
            !pg_err.contains("Traceback"),
            "must not emit Python traceback"
        );
        assert!(
            pg_err.contains("outside polargraph") || pg_err.contains("magnitudes must be"),
            "unexpected polargraph failure message for {bad_off}: {pg_err}"
        );
    }
    for bad_args in [
        &["--kinematics", "polargraph", "--motor-span-mm", "nan"][..],
        &["--kinematics", "polargraph", "--motor-span-mm", "1e200"][..],
        &["--kinematics", "fivebar", "--base-span-mm", "0"][..],
        &["--kinematics", "fivebar", "--l1-mm", "1e200"][..],
    ] {
        let mut argv = vec![raw_path.to_str().unwrap()];
        argv.extend_from_slice(bad_args);
        let bad = run_py(&argv);
        assert_eq!(
            bad.status.code(),
            Some(2),
            "bad args {bad_args:?} must exit 2"
        );
        assert!(
            !String::from_utf8_lossy(&bad.stderr).contains("Traceback"),
            "must not emit Python traceback"
        );
    }

    // 6. Five-bar parallel SCARA IK/FK, transmission angle guard, subdivision & Type-2 foldover check.
    let fb_raw = run_py(&[
        raw_path.to_str().unwrap(),
        "--kinematics",
        "fivebar",
        "--output-format",
        "summary",
    ]);
    let fb_sub = run_py(&[
        sub_path.to_str().unwrap(),
        "--kinematics",
        "fivebar",
        "--output-format",
        "summary",
    ]);
    let fb_jsonl = run_py(&[
        raw_path.to_str().unwrap(),
        "--kinematics",
        "fivebar",
        "--output-format",
        "jsonl",
    ]);
    let fb_csv = run_py_stdin(
        &["-", "--kinematics", "fivebar", "--output-format", "csv"],
        &raw_buf,
    );
    assert!(fb_raw.status.success(), "{fb_raw:?}");
    assert!(fb_sub.status.success(), "{fb_sub:?}");
    assert!(fb_jsonl.status.success(), "{fb_jsonl:?}");
    assert!(fb_csv.status.success(), "{fb_csv:?}");
    assert!(
        String::from_utf8(fb_csv.stdout)
            .unwrap()
            .starts_with("block_id,")
    );
    let fb_raw_sum: Value = serde_json::from_slice(&fb_raw.stdout).unwrap();
    let fb_sub_sum: Value = serde_json::from_slice(&fb_sub.stdout).unwrap();
    assert_eq!(fb_raw_sum["frame"], "base_center_up");
    assert_eq!(fb_raw_sum["assembly"], "outward");
    assert!(fb_raw_sum["max_fk_error_mm"].as_f64().unwrap() < 1e-9);
    assert!(fb_sub_sum["max_fk_error_mm"].as_f64().unwrap() < 1e-9);
    assert!(
        fb_sub_sum["max_chord_error_mm"].as_f64().unwrap()
            < fb_raw_sum["max_chord_error_mm"].as_f64().unwrap(),
        "subdivision must reduce fivebar chord error: sub={fb_sub_sum} vs raw={fb_raw_sum}"
    );
    let g_rng = fb_raw_sum["transmission_angle_range_deg"]
        .as_array()
        .unwrap();
    assert!(
        g_rng[0].as_f64().unwrap() >= 12.0 && g_rng[1].as_f64().unwrap() <= 168.0,
        "transmission angle out of safe band: {fb_raw_sum}"
    );
    let half_c = 0.5 * fb_raw_sum["base_span_mm"].as_f64().unwrap();
    let fb_l1 = fb_raw_sum["l1_mm"].as_f64().unwrap();
    let fb_l2 = fb_raw_sum["l2_mm"].as_f64().unwrap();
    for line in String::from_utf8(fb_jsonl.stdout).unwrap().lines().take(32) {
        let row: Value = serde_json::from_str(line).unwrap();
        let x = row["x_mm"].as_f64().unwrap();
        let y = row["y_mm"].as_f64().unwrap();
        let tl = row["theta_left_rad"].as_f64().unwrap();
        let tr = row["theta_right_rad"].as_f64().unwrap();
        let gamma = row["transmission_deg"].as_f64().unwrap();
        let el_x = -half_c + fb_l1 * tl.cos();
        let el_y = fb_l1 * tl.sin();
        let er_x = half_c + fb_l1 * tr.cos();
        let er_y = fb_l1 * tr.sin();
        assert!(((x - el_x).hypot(y - el_y) - fb_l2).abs() < 1e-2);
        assert!(((x - er_x).hypot(y - er_y) - fb_l2).abs() < 1e-2);
        let e_dist = (er_x - el_x).hypot(er_y - el_y);
        let exp_g = ((2.0 * fb_l2 * fb_l2 - e_dist * e_dist) / (2.0 * fb_l2 * fb_l2))
            .clamp(-1.0, 1.0)
            .acos()
            .to_degrees();
        assert!((gamma - exp_g).abs() < 0.05, "gamma={gamma} vs exp={exp_g}");
    }
    let fb_bad = run_py(&[
        raw_path.to_str().unwrap(),
        "--kinematics",
        "fivebar",
        "--l1-mm",
        "150",
        "--l2-mm",
        "150",
        "--offset-mm=-74,-140",
    ]);
    assert_eq!(
        fb_bad.status.code(),
        Some(2),
        "fivebar foldover/singularity must exit with 2"
    );
    let fb_bad_err = String::from_utf8_lossy(&fb_bad.stderr);
    assert!(
        !fb_bad_err.contains("Traceback"),
        "must not emit Python traceback"
    );
    assert!(
        fb_bad_err.contains("elbow chord"),
        "unexpected fivebar failure message: {fb_bad_err}"
    );
}

#[test]
fn gcode_preflight_verifies_profiles_and_catches_firmware_hazards() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let repo_root = manifest_dir.parent().unwrap().parent().unwrap();
    let script = repo_root.join("examples/plotter/plotter_gcode_preflight.py");
    assert!(script.is_file(), "missing {}", script.display());
    let font = repo_root.join("assets/font_assets/霞鹜文楷.ttf");
    let bin = env!("CARGO_BIN_EXE_panache-plot");

    let run_plot = |args: &[&str], input: Option<&str>| -> Vec<u8> {
        let mut cmd = Command::new(bin);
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
        let out = child.wait_with_output().unwrap();
        assert!(
            out.status.success(),
            "panache-plot failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        out.stdout
    };

    let run_preflight = |args: &[&str], gcode: &[u8]| -> std::process::Output {
        let mut child = Command::new("python3")
            .arg(&script)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child.stdin.as_mut().unwrap().write_all(gcode).unwrap();
        child.wait_with_output().unwrap()
    };

    let parse_json = |out: &std::process::Output| -> Value {
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(
            !stderr.contains("Traceback"),
            "unexpected Python traceback: {stderr}"
        );
        serde_json::from_slice(&out.stdout).expect("valid preflight JSON")
    };

    // 1. All 5 real machine profiles pass with identical calibration geometry.
    for (profile, expect_dialect, expect_lift) in [
        ("writerstudio-z", "grbl-1.1", "z_axis"),
        ("eleksdraw-servo", "grbl-1.1", "servo:grbl_m3"),
        ("idraw-grbl", "grbl-1.1", "servo:grbl_m3"),
        ("corexy-marlin", "marlin", "servo:marlin_m280"),
        ("klipper-pen", "klipper", "servo:klipper_set_servo"),
    ] {
        let gc = run_plot(&["--calibration", "--profile", profile], None);
        let out = run_preflight(&["-", "--bed-mm", "220,297", "--format", "json"], &gc);
        assert_eq!(
            out.status.code(),
            Some(0),
            "{profile} failed: stdout={} stderr={}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        let r = parse_json(&out);
        assert_eq!(r["ok"], true);
        assert_eq!(r["dialect"], expect_dialect);
        assert_eq!(r["lift_mode"], expect_lift);
        assert_eq!(r["strokes"], 102);
        assert_eq!(r["pen_lifts"], 102);
        assert_eq!(r["final_pen_state"], "up");
        assert!((r["pen_down_mm"].as_f64().unwrap() - 1310.73).abs() < 0.2);
    }

    // 2. Reversed servo linkage (`pen_up=110 > pen_down=45`) and grblHAL M68 dialect.
    let rev_gc = run_plot(
        &[
            "--calibration",
            "-f",
            "gcode",
            "--lift",
            "servo",
            "--pen-up",
            "110",
            "--pen-down",
            "45",
        ],
        None,
    );
    let rev_out = run_preflight(&["-", "--dialect", "grbl-1.1", "--format", "json"], &rev_gc);
    assert_eq!(rev_out.status.code(), Some(0));
    let rev_json = parse_json(&rev_out);
    assert_eq!(rev_json["strokes"], 102);
    assert_eq!(rev_json["final_pen_state"], "up");

    let hal_gc = run_plot(
        &[
            "--calibration",
            "-f",
            "gcode",
            "--lift",
            "servo",
            "--servo-dialect",
            "grblhal-m68",
            "--pen-up",
            "20",
            "--pen-down",
            "80",
        ],
        None,
    );
    let hal_ok = run_preflight(&["-", "--dialect", "grblhal", "--format", "json"], &hal_gc);
    assert_eq!(hal_ok.status.code(), Some(0));
    assert_eq!(parse_json(&hal_ok)["lift_mode"], "servo:grblhal_m68");
    let hal_bad = run_preflight(&["-", "--dialect", "marlin", "--format", "json"], &hal_gc);
    assert_eq!(hal_bad.status.code(), Some(2));
    assert!(
        parse_json(&hal_bad)["errors"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["code"] == "E_DIALECT_INCOMPAT")
    );

    // 3. `corexy-marlin` M280/M73 must fail under `--dialect grbl-1.1`.
    let marlin_gc = run_plot(&["--calibration", "--profile", "corexy-marlin"], None);
    let marlin_on_grbl = run_preflight(
        &["-", "--dialect", "grbl-1.1", "--format", "json"],
        &marlin_gc,
    );
    assert_eq!(marlin_on_grbl.status.code(), Some(2));
    let mog = parse_json(&marlin_on_grbl);
    assert_eq!(mog["ok"], false);
    assert!(
        mog["errors"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["code"] == "E_DIALECT_INCOMPAT")
    );

    // 4. Multi-color manuscript with `--pause-on-color` counts pen swaps & matches `--inspect`.
    let text = "黑\\textcolor{red}{红}\n";
    let inspect_bytes = run_plot(
        &[
            "--font",
            font.to_str().unwrap(),
            "--profile",
            "writerstudio-z",
            "--seed",
            "7",
            "--inspect",
        ],
        Some(text),
    );
    let inspect_json: Value = serde_json::from_slice(&inspect_bytes).unwrap();
    let expected_strokes = inspect_json["totals"]["strokes"].as_u64().unwrap();
    let multi_gc = run_plot(
        &[
            "--font",
            font.to_str().unwrap(),
            "--profile",
            "writerstudio-z",
            "--seed",
            "7",
        ],
        Some(text),
    );
    let multi_out = run_preflight(&["-", "--format", "json"], &multi_gc);
    assert_eq!(multi_out.status.code(), Some(0));
    let multi_json = parse_json(&multi_out);
    assert_eq!(multi_json["strokes"].as_u64().unwrap(), expected_strokes);
    assert!(multi_json["pen_swaps"].as_u64().unwrap() >= 1);

    // 5. Synthetic firmware hazards (all exit 2, zero traceback).
    let long_line = format!("G1 X10 Y10 F1200 {}\n", "X10 ".repeat(22));
    let cases: &[(&[&str], &str, &str)] = &[
        (
            &["-", "--format", "json"],
            "G21\nG90\nG0 Z0\nG0 X20 Y20\nG0 Z3\nM2\n",
            "E_DRAG_RAPID",
        ),
        (
            &["-", "--format", "json"],
            "G21\nG90\nG0 Z3\nG0 X10 Y10\nG1 Z0\nG1 X20 Y10\nG0 Z3\nM2\n",
            "E_NO_FEEDRATE",
        ),
        (
            &["-", "--format", "json"],
            "G20\nG90\nG0 Z3\nM2\n",
            "E_NON_METRIC",
        ),
        (
            &["-", "--bed-mm", "100,100", "--format", "json"],
            "G21\nG90\nG0 Z3\nG0 X120 Y10\nM2\n",
            "E_BED_BOUNDS",
        ),
        (
            &["-", "--format", "json"],
            "G21\nG90\nG0 Z3\nG1 Z0 F600\nG1 X10 Y10 F1200\nM2\n",
            "E_END_PEN_DOWN",
        ),
        (
            &["-", "--format", "json"],
            "G21\nG90\nG0 XNaN Y0\nM2\n",
            "E_BAD_NUMBER",
        ),
        (
            &["-", "--format", "json"],
            "G21\nG90\nG4 P-1\nM2\n",
            "E_BAD_NUMBER",
        ),
        (
            &["-", "--dialect", "grbl-1.1", "--format", "json"],
            "G21\nG90\nM73P50R2\nM2\n",
            "E_DIALECT_INCOMPAT",
        ),
        (
            &["-", "--dialect", "grbl-1.1", "--format", "json"],
            &long_line,
            "E_DIALECT_INCOMPAT",
        ),
    ];
    for (args, sample, expected_code) in cases {
        let out = run_preflight(args, sample.as_bytes());
        assert_eq!(
            out.status.code(),
            Some(2),
            "case {expected_code} expected exit 2, got {:?}: stdout={} stderr={}",
            out.status.code(),
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        let parsed = parse_json(&out);
        assert!(
            parsed["errors"]
                .as_array()
                .unwrap()
                .iter()
                .any(|e| e["code"] == *expected_code),
            "case {expected_code} missing error code in {parsed}"
        );
    }

    // 6. `--strict` promotes warnings (unlifted rapid) to exit 2.
    let warn_gc = b"G21\nG90\nG0 X10 Y10\nM2\n";
    let ok_warn = run_preflight(&["-", "--format", "json"], warn_gc);
    assert_eq!(ok_warn.status.code(), Some(0));
    let strict_warn = run_preflight(&["-", "--strict", "--format", "json"], warn_gc);
    assert_eq!(strict_warn.status.code(), Some(2));

    // 7. Round 12 audit regression cases.
    // 7a. M5 after GrblM3 must NOT flip servo_kind to laser_m3 (subsequent M3 S110 stays pen-up).
    let grbl_m5 =
        b"G21\nG90\nM3 S110\nG0 X5 Y5\nM3 S45\nG1 X15 Y5 F1200\nM5\nM3 S110\nG0 X20 Y20\nM2\n";
    let gm5_out = run_preflight(&["-", "--dialect", "grbl-1.1", "--format", "json"], grbl_m5);
    assert_eq!(
        gm5_out.status.code(),
        Some(0),
        "M5 after GrblM3 broke modal state: {}",
        String::from_utf8_lossy(&gm5_out.stdout)
    );
    let gm5 = parse_json(&gm5_out);
    assert_eq!(gm5["lift_mode"], "servo:grbl_m3");
    assert_eq!(gm5["final_pen_state"], "up");
    assert_eq!(gm5["strokes"], 1);

    // 7b. LaserM3M5 & grblHAL M67 alias pass cleanly.
    let laser_gc = b"G21\nG90\nM5\nG0 X5 Y5\nM3 S100\nG1 X15 Y5 F1200\nM5\nM2\n";
    let laser_out = run_preflight(
        &["-", "--dialect", "grbl-1.1", "--format", "json"],
        laser_gc,
    );
    assert_eq!(laser_out.status.code(), Some(0));
    assert_eq!(parse_json(&laser_out)["lift_mode"], "servo:laser_m3_m5");

    let m67_gc = b"G21\nG90\nM67 E0 Q20\nG0 X5 Y5\nM67 E0 Q80\nG1 X15 Y5 F1200\nM67 E0 Q20\nM2\n";
    let m67_out = run_preflight(&["-", "--dialect", "grblhal", "--format", "json"], m67_gc);
    assert_eq!(m67_out.status.code(), Some(0));
    assert_eq!(parse_json(&m67_out)["lift_mode"], "servo:grblhal_m68");

    // 7c. G4 P150 dwell unit trap: 0.15 s in Marlin vs 150 s in GRBL 1.1.
    let g4_gc = b"G21\nG90\nG4 P150\nM2\n";
    let g4_marlin = parse_json(&run_preflight(
        &["-", "--dialect", "marlin", "--format", "json"],
        g4_gc,
    ));
    let g4_grbl = parse_json(&run_preflight(
        &["-", "--dialect", "grbl-1.1", "--format", "json"],
        g4_gc,
    ));
    assert!(
        (g4_marlin["estimated_seconds"].as_f64().unwrap() - 0.2).abs() <= 0.1,
        "{g4_marlin}"
    );
    assert!(
        (g4_grbl["estimated_seconds"].as_f64().unwrap() - 150.0).abs() <= 0.1,
        "{g4_grbl}"
    );

    // 7d. Malformed WORD_RE tails (`Y1..2`), duplicate params, fractional M-code, diagonal rapid lift,
    //     non-finite word, and out-of-range M280/M68 servo values all exit 2 with E_BAD_NUMBER / E_DRAG_RAPID.
    let extra_errs: &[(&[&str], &str, &str)] = &[
        (
            &["-", "--format", "json"],
            "G21\nG90\nG0 Z3\nG0 X10 Y1..2 Z0\nM2\n",
            "E_BAD_NUMBER",
        ),
        (
            &["-", "--format", "json"],
            "G21\nG90\nG0 Z3\nG1 X1000000 X10 F1200\nM2\n",
            "E_BAD_NUMBER",
        ),
        (
            &["-", "--format", "json"],
            "G21\nG90\nM3.4\nM2\n",
            "E_BAD_NUMBER",
        ),
        (
            &["-", "--format", "json"],
            "G21\nG90\nG1 X1e999 Y10 F1200\nM2\n",
            "E_BAD_NUMBER",
        ),
        (
            &["-", "--format", "json"],
            "G21\nG90\nG0 Z0\nG0 Z3 X20 Y20\nM2\n",
            "E_DRAG_RAPID",
        ),
        (
            &["-", "--dialect", "marlin", "--format", "json"],
            "G21\nG90\nM280 P0 S210\nM2\n",
            "E_BAD_NUMBER",
        ),
        (
            &["-", "--dialect", "grblhal", "--format", "json"],
            "G21\nG90\nM68 E0 Q120\nM2\n",
            "E_BAD_NUMBER",
        ),
        (
            &["-", "--format", "json"],
            "G21\nG90\nG1 Z0\nM2\n",
            "E_NO_FEEDRATE",
        ),
    ];
    for (args, sample, expected_code) in extra_errs {
        let out = run_preflight(args, sample.as_bytes());
        assert_eq!(out.status.code(), Some(2), "case {expected_code}: {sample}");
        let parsed = parse_json(&out);
        assert!(
            parsed["errors"]
                .as_array()
                .unwrap()
                .iter()
                .any(|e| e["code"] == *expected_code),
            "case {expected_code} missing in {parsed}"
        );
    }

    // 7e. G2 arc warning, G91 relative travel, `(a;b)` comment, and M730 not misdetected as marlin.
    let arc_rel =
        b"G21\nG91\nG0 Z3\nG0 X10 Y0\nG1 Z-3 F600\nG2 X10 Y0 I5 J0 F1200\nG0 Z3\nM730\nM2\n";
    let ar_out = run_preflight(&["-", "--format", "json"], arc_rel);
    assert_eq!(ar_out.status.code(), Some(0));
    let ar_json = parse_json(&ar_out);
    assert_eq!(ar_json["dialect"], "grbl-1.1");
    assert_eq!(ar_json["final_xy_mm"], json!([20.0, 0.0]));
    assert!(
        ar_json["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["code"] == "W_ARC_APPROX")
    );
    let paren_semi = b"G21\nG90\nG0 Z3\nG1 Z0 (note;keep) F600\nG1 X10 Y0\nG0 Z3\nM2\n";
    let ps_out = run_preflight(&["-", "--format", "json"], paren_semi);
    assert_eq!(ps_out.status.code(), Some(0));
    assert_eq!(parse_json(&ps_out)["pen_down_mm"], 10.0);

    // 7f. Summary `-o`, missing file, and invalid UTF-8 handling (zero traceback).
    let tmp = tempfile::tempdir().unwrap();
    let out_file = tmp.path().join("report.txt");
    let sum_out = run_preflight(
        &["-", "--format", "summary", "-o", out_file.to_str().unwrap()],
        grbl_m5,
    );
    assert_eq!(sum_out.status.code(), Some(0));
    let summary_text = std::fs::read_to_string(&out_file).unwrap();
    assert!(summary_text.contains("Preflight: PASS"));

    let missing = Command::new("python3")
        .arg(&script)
        .arg(tmp.path().join("missing.gcode"))
        .output()
        .unwrap();
    assert_eq!(missing.status.code(), Some(2));
    assert!(!String::from_utf8_lossy(&missing.stderr).contains("Traceback"));

    let bad_utf8 = run_preflight(&["-"], &[0xff, 0xfe]);
    assert_eq!(bad_utf8.status.code(), Some(2));
    assert!(!String::from_utf8_lossy(&bad_utf8.stderr).contains("Traceback"));
}

#[test]
fn hpgl_preflight_verifies_panache_exports_and_catches_carousel_hazards() {
    let script = repo_root().join("examples/plotter/plotter_hpgl_preflight.py");
    assert!(script.is_file(), "missing {}", script.display());

    let run_preflight = |args: &[&str], stdin_bytes: &[u8]| {
        let mut child = Command::new("python3")
            .env("PYTHONUTF8", "1")
            .env("PYTHONIOENCODING", "utf-8")
            .arg(&script)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn plotter_hpgl_preflight.py");
        child
            .stdin
            .as_mut()
            .unwrap()
            .write_all(stdin_bytes)
            .unwrap();
        child.wait_with_output().unwrap()
    };

    let parse_json = |out: &std::process::Output| -> Value {
        serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
            panic!(
                "invalid json stdout ({e}): {}\nstderr: {}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            )
        })
    };

    // 1. Real Panache multi-color carousel HP-GL export passes --strict cleanly (including explicit PU; before SP2;).
    let cal = writerstudio::calibration_book(writerstudio::CalibrationSpec {
        width_mm: 148.0,
        height_mm: 210.0,
        pen_mm: 0.35,
    })
    .unwrap();
    let cancel = Cancellation::default();
    let mut hpgl_carousel = Vec::new();
    cal.write_hpgl(
        0,
        &writerstudio::HpglConfig {
            velocity_cm_s: Some(18),
            force: Some(3),
            pen_carousel: true,
            bed_mm: Some([148.0, 210.0]),
            ..writerstudio::HpglConfig::default()
        },
        &mut hpgl_carousel,
        &cancel,
    )
    .unwrap();
    let out_carousel = run_preflight(
        &["-", "--bed-mm", "148,210", "--strict", "--format", "json"],
        &hpgl_carousel,
    );
    assert_eq!(
        out_carousel.status.code(),
        Some(0),
        "carousel hpgl failed: stdout={} stderr={}",
        String::from_utf8_lossy(&out_carousel.stdout),
        String::from_utf8_lossy(&out_carousel.stderr)
    );
    let rep_carousel = parse_json(&out_carousel);
    assert_eq!(rep_carousel["ok"], true);
    assert_eq!(rep_carousel["error_count"], 0);
    assert_eq!(rep_carousel["warning_count"], 0);
    assert_eq!(rep_carousel["is_framing_only"], false);
    assert!(rep_carousel["strokes"].as_u64().unwrap() > 0);
    assert_eq!(rep_carousel["final_pen_state"], "up");
    assert_eq!(rep_carousel["final_pen_slot"], 0);

    // 2. Single-pen HP-GL and frame-hpgl (`is_framing_only: true`) pass --strict cleanly.
    let mut hpgl_single = Vec::new();
    cal.write_hpgl(
        0,
        &writerstudio::HpglConfig {
            pen_carousel: false,
            bed_mm: Some([148.0, 210.0]),
            ..writerstudio::HpglConfig::default()
        },
        &mut hpgl_single,
        &cancel,
    )
    .unwrap();
    let out_single = run_preflight(
        &["-", "--bed-mm", "148,210", "--strict", "--format", "json"],
        &hpgl_single,
    );
    assert_eq!(out_single.status.code(), Some(0));
    assert_eq!(parse_json(&out_single)["warning_count"], 0);

    let mut hpgl_frame = Vec::new();
    cal.write_hpgl(
        0,
        &writerstudio::HpglConfig {
            frame_only: true,
            bed_mm: Some([148.0, 210.0]),
            ..writerstudio::HpglConfig::default()
        },
        &mut hpgl_frame,
        &cancel,
    )
    .unwrap();
    let out_frame = run_preflight(
        &["-", "--bed-mm", "148,210", "--strict", "--format", "json"],
        &hpgl_frame,
    );
    assert_eq!(out_frame.status.code(), Some(0));
    let rep_frame = parse_json(&out_frame);
    assert_eq!(rep_frame["is_framing_only"], true);
    assert_eq!(rep_frame["error_count"], 0);
    assert_eq!(rep_frame["warning_count"], 0);

    // 3. `panache-plot --profile hp7475a --format hpgl` passes with `--max-pens 6` under --strict.
    let bin = env!("CARGO_BIN_EXE_panache-plot");
    let cli_hpgl = Command::new(bin)
        .args([
            "--calibration",
            "--profile",
            "hp7475a",
            "--paper",
            "a5",
            "--format",
            "hpgl",
            "--bed-mm",
            "148,210",
        ])
        .output()
        .expect("run panache-plot --profile hp7475a");
    assert!(
        cli_hpgl.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&cli_hpgl.stderr)
    );
    let out_cli = run_preflight(
        &[
            "-",
            "--bed-mm",
            "148,210",
            "--max-pens",
            "6",
            "--strict",
            "--format",
            "json",
        ],
        &cli_hpgl.stdout,
    );
    assert_eq!(
        out_cli.status.code(),
        Some(0),
        "hp7475a profile output failed strict check: {}",
        String::from_utf8_lossy(&out_cli.stdout)
    );

    // 4. Synthetic hazard cases catch every critical HP-GL carousel & protocol mistake.
    let hazards: &[(&[&str], &str, &[&str])] = &[
        (
            &["-", "--max-pens", "6", "--format", "json"],
            "IN;SP7;PU100,100;PD200,200;PU;SP0;\n",
            &["E_INVALID_CAROUSEL_SLOT"],
        ),
        (
            &["-", "--format", "json"],
            "IN;SP1;PU100,100;PD200,200;SP2;PU;SP0;\n",
            &["E_PEN_SWAP_DOWN"],
        ),
        (
            &["-", "--format", "json"],
            "IN;SP0;PD100,100;PU;SP0;\n",
            &["E_DRAW_WITHOUT_PEN"],
        ),
        (
            &["-", "--format", "json"],
            "IN;SP1;PA120.5,200;PU;SP0;\n",
            &["E_FLOAT_COORD"],
        ),
        (
            &["-", "--format", "json"],
            "IN;SP1;PA100,200,300;PU;SP0;\n",
            &["E_ODD_COORD_COUNT"],
        ),
        (
            &["-", "--format", "json"],
            "IN;SP1;VS150;FS9;PU;SP0;\n",
            &["E_PARAM_RANGE"],
        ),
        (
            &["-", "--bed-mm", "297,210", "--format", "json"],
            "IN;SP1;PD20000,100;\n",
            &["E_BED_BOUNDS", "E_END_PEN_DOWN"],
        ),
    ];
    for (args, sample, expected) in hazards {
        let out = run_preflight(args, sample.as_bytes());
        assert_eq!(out.status.code(), Some(2), "expected exit 2 for {sample:?}");
        let parsed = parse_json(&out);
        assert_eq!(parsed["ok"], false);
        let codes: Vec<&str> = parsed["errors"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e["code"].as_str().unwrap())
            .collect();
        for exp in *expected {
            assert!(
                codes.contains(exp),
                "missing {exp} in {codes:?} for {sample:?}"
            );
        }
    }

    // 5. Warnings (uncapped SP1, missing IN, >80 char line, -0, LB...ETX safety, non-UTF8 / missing file).
    let warn_hpgl = b"SP1;PU-0,0;LBSP9;PD9999,9999;\x03PU100,100;\n";
    let warn_out = run_preflight(&["-", "--format", "json"], warn_hpgl);
    assert_eq!(warn_out.status.code(), Some(0));
    let wjson = parse_json(&warn_out);
    assert_eq!(wjson["error_count"], 0);
    let wcodes: Vec<&str> = wjson["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| w["code"].as_str().unwrap())
        .collect();
    assert!(wcodes.contains(&"W_MISSING_INIT"), "{wcodes:?}");
    assert!(wcodes.contains(&"W_NEG_ZERO"), "{wcodes:?}");
    assert!(wcodes.contains(&"W_END_PEN_UNCAPPED"), "{wcodes:?}");
    let strict_out = run_preflight(&["-", "--strict", "--format", "json"], warn_hpgl);
    assert_eq!(strict_out.status.code(), Some(2));

    // 6. Audit regression cases: 5000-digit int (zero traceback), unterminated LB, semicolon-free PA/PD,
    //    E_NON_ASCII, and >80-char W_LINE_LEN.
    let huge_int = format!("IN;SP1;PD{},100;PU;SP0;\n", "9".repeat(5000));
    let huge_out = run_preflight(&["-", "--format", "json"], huge_int.as_bytes());
    assert_eq!(huge_out.status.code(), Some(2));
    assert!(!String::from_utf8_lossy(&huge_out.stderr).contains("Traceback"));
    let huge_json = parse_json(&huge_out);
    assert!(
        huge_json["errors"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["code"] == "E_COORD_OVERFLOW")
    );

    let leading_zeros = format!("IN;SP1;PD{}100,100;PU;SP0;\n", "0".repeat(5000));
    let lz_out = run_preflight(&["-", "--format", "json"], leading_zeros.as_bytes());
    assert_eq!(lz_out.status.code(), Some(0));
    assert!(!String::from_utf8_lossy(&lz_out.stderr).contains("Traceback"));

    let unterm_lb = b"IN;SP1;LBhello without etx\n";
    let lb_out = run_preflight(&["-", "--format", "json"], unterm_lb);
    assert_eq!(lb_out.status.code(), Some(2));
    assert!(
        parse_json(&lb_out)["errors"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["code"] == "E_UNTERMINATED_LABEL")
    );

    let no_semi = b"IN;SP1;PA100,200PD300,400PU;SP0;\n";
    let ns_out = run_preflight(&["-", "--strict", "--format", "json"], no_semi);
    assert_eq!(
        ns_out.status.code(),
        Some(0),
        "semicolon-free HP-GL failed: {}",
        String::from_utf8_lossy(&ns_out.stdout)
    );
    assert_eq!(parse_json(&ns_out)["strokes"], 1);

    let non_ascii = "IN;SP1;LB中文\x03PU;SP0;\n";
    let na_out = run_preflight(&["-", "--format", "json"], non_ascii.as_bytes());
    assert_eq!(na_out.status.code(), Some(2));
    assert!(
        parse_json(&na_out)["errors"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["code"] == "E_NON_ASCII")
    );

    let long_line = format!(
        "IN;SP1;PU0,0;PD{};PU;SP0;\n",
        (1..=14)
            .map(|i| format!("{},{}", i * 10, i * 10))
            .collect::<Vec<_>>()
            .join(",")
    );
    assert!(long_line.len() > 80);
    let ll_out = run_preflight(&["-", "--format", "json"], long_line.as_bytes());
    assert_eq!(ll_out.status.code(), Some(0));
    assert!(
        parse_json(&ll_out)["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["code"] == "W_LINE_LEN")
    );

    let bad_utf8 = run_preflight(&["-"], &[0xff, 0xfe]);
    assert_eq!(bad_utf8.status.code(), Some(2));
    assert!(!String::from_utf8_lossy(&bad_utf8.stderr).contains("Traceback"));

    let tmp = tempfile::tempdir().unwrap();
    let missing = Command::new("python3")
        .arg(&script)
        .arg(tmp.path().join("missing.hpgl"))
        .output()
        .unwrap();
    assert_eq!(missing.status.code(), Some(2));
    assert!(!String::from_utf8_lossy(&missing.stderr).contains("Traceback"));

    let out_file = tmp.path().join("hpgl_report.txt");
    let sum_out = run_preflight(
        &["-", "--format", "summary", "-o", out_file.to_str().unwrap()],
        &hpgl_carousel,
    );
    assert_eq!(sum_out.status.code(), Some(0));
    let summary_text = fs::read_to_string(&out_file).unwrap();
    assert!(summary_text.contains("HP-GL Preflight: PASS"));
}

#[test]
fn squared_grid_plotter_json_validates_against_schema() {
    let schema = load_schema();
    let bin = env!("CARGO_BIN_EXE_panache-plot");
    let font = repo_root().join("assets/font_assets/霞鹜文楷.ttf");
    let mut child = Command::new(bin)
        .args([
            "--font",
            font.to_str().unwrap(),
            "--paper",
            "a5",
            "--grid",
            "--grid-cell-mm",
            "8",
            "--margin-mm",
            "14",
            "--first-line-indent",
            "--format",
            "json",
            "--seed",
            "42",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn panache-plot --grid");
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all("方格稿纸排版".as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(
        out.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&out.stderr)
    );
    let doc: Value = serde_json::from_slice(&out.stdout).unwrap();
    validate(&schema, &schema, &doc, "$").unwrap();
    assert_eq!(doc["pages"][0]["guide"]["style"], "grid");
    assert_eq!(
        doc["pages"][0]["guide"]["ruling_x_mm"]
            .as_array()
            .unwrap()
            .len(),
        16
    );
}

#[test]
fn svg_preflight_verifies_panache_svg_modes_and_catches_plotter_traps() {
    let script = repo_root().join("examples/plotter/plotter_svg_preflight.py");
    let bin = env!("CARGO_BIN_EXE_panache-plot");
    let font = repo_root().join("assets/font_assets/霞鹜文楷.ttf");

    let run_panache = |args: &[&str], input: &str| -> Vec<u8> {
        let mut child = Command::new(bin)
            .args(args)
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
        let out = child.wait_with_output().unwrap();
        assert!(
            out.status.success(),
            "panache-plot {args:?} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        out.stdout
    };

    let run_preflight = |args: &[&str], input: &[u8]| {
        let mut child = Command::new("python3")
            .arg(&script)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn plotter_svg_preflight.py");
        child.stdin.as_mut().unwrap().write_all(input).unwrap();
        let out = child.wait_with_output().unwrap();
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(
            !stderr.contains("Traceback"),
            "unexpected Python traceback: {stderr}"
        );
        out
    };
    let parse_json = |out: &std::process::Output| -> Value {
        serde_json::from_slice(&out.stdout).expect("valid JSON report")
    };

    let sample = "春眠不觉晓\n\\textcolor{red}{E = mc^2}";
    let font_s = font.to_str().unwrap();

    // 1. All 5 Panache SvgGrouping modes (including A5 `--grid` with `%0-guide`, `!pause-pen-*`, `%0-travel`, `%0-direction`)
    //    must pass `--strict --require-physical-units` with 0 errors and 0 warnings.
    for (grouping, extra_flags, expect_skipped, expect_pause) in [
        ("blocks", &[][..], false, false),
        ("by-color", &[][..], false, false),
        ("by-kind", &[][..], false, false),
        (
            "axidraw",
            &["--grid", "--grid-cell-mm", "8", "--margin-mm", "14"][..],
            true,
            true,
        ),
        (
            "preview",
            &["--grid", "--grid-cell-mm", "8", "--margin-mm", "14"][..],
            true,
            true,
        ),
    ] {
        let mut argv = vec![
            "--font",
            font_s,
            "--paper",
            "a5",
            "-f",
            "svg",
            "--svg-grouping",
            grouping,
            "--seed",
            "7",
        ];
        argv.extend_from_slice(extra_flags);
        let svg_bytes = run_panache(&argv, sample);
        let pf = run_preflight(
            &[
                "-",
                "--bed-mm",
                "148,210",
                "--require-physical-units",
                "--strict",
                "--format",
                "json",
            ],
            &svg_bytes,
        );
        assert_eq!(
            pf.status.code(),
            Some(0),
            "grouping={grouping} failed: stdout={} stderr={}",
            String::from_utf8_lossy(&pf.stdout),
            String::from_utf8_lossy(&pf.stderr)
        );
        let rep = parse_json(&pf);
        assert_eq!(rep["ok"], true);
        assert_eq!(rep["physical_units"], true);
        assert!(rep["stroke_count"].as_u64().unwrap() > 0);
        assert_eq!(rep["errors"].as_array().unwrap().len(), 0);
        assert_eq!(rep["warnings"].as_array().unwrap().len(), 0);
        if expect_skipped {
            let sk = rep["skipped_layers"].as_array().unwrap();
            assert!(sk.iter().any(|v| v == "%0-guide"));
            if grouping == "preview" {
                assert!(sk.iter().any(|v| v == "%0-travel"));
                assert!(sk.iter().any(|v| v == "%0-direction"));
            }
        }
        if expect_pause {
            assert!(!rep["pause_layers"].as_array().unwrap().is_empty());
        }
    }

    // 2. Security & parser hardening: XXE/DOCTYPE bomb and 5000-digit numeric token.
    let doctype_bomb = br##"<?xml version="1.0"?>
<!DOCTYPE svg [<!ENTITY lol "lol">]>
<svg xmlns="http://www.w3.org/2000/svg" width="50mm" height="50mm" viewBox="0 0 50 50">
  <g fill="none" stroke="#000"><path d="M5 5 L20 20"/></g>
</svg>"##;
    let bomb_out = run_preflight(&["-", "--format", "json"], doctype_bomb);
    assert_eq!(bomb_out.status.code(), Some(2));
    assert!(
        parse_json(&bomb_out)["errors"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["code"] == "E_UNSAFE_XML")
    );

    let huge_num = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="50mm" height="50mm" viewBox="0 0 50 50"><g fill="none"><path d="M{} 5 L10 10"/></g></svg>"#,
        "9".repeat(5000)
    );
    let huge_out = run_preflight(&["-", "--format", "json"], huge_num.as_bytes());
    assert_eq!(huge_out.status.code(), Some(2));
    assert!(
        parse_json(&huge_out)["errors"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["code"] == "E_INVALID_COORD")
    );

    // Audit regressions: 1500-deep `<g>` nesting (`E_MALFORMED_XML`), 5000-digit layer label, and `1e308` hypot overflow.
    let deep_g = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="50mm" height="50mm" viewBox="0 0 50 50">{}<path d="M1 1 L2 2"/>{}</svg>"#,
        "<g>".repeat(1500),
        "</g>".repeat(1500)
    );
    let deep_out = run_preflight(&["-", "--format", "json"], deep_g.as_bytes());
    assert_eq!(deep_out.status.code(), Some(2));
    assert!(
        parse_json(&deep_out)["errors"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["code"] == "E_MALFORMED_XML")
    );

    let huge_layer = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:inkscape="http://www.inkscape.org/namespaces/inkscape" width="50mm" height="50mm" viewBox="0 0 50 50"><g inkscape:groupmode="layer" inkscape:label="{}-pen" fill="none"><path d="M5 5 L15 15"/></g></svg>"#,
        "9".repeat(5000)
    );
    let layer_out = run_preflight(&["-", "--format", "json"], huge_layer.as_bytes());
    assert_eq!(layer_out.status.code(), Some(0));
    let layer_rep = parse_json(&layer_out);
    assert_eq!(layer_rep["stroke_count"], 1);
    assert_eq!(layer_rep["pen_layers"][0]["number"], Value::Null);

    let ovf_svg = br#"<svg xmlns="http://www.w3.org/2000/svg" width="50mm" height="50mm" viewBox="0 0 50 50"><g fill="none"><path d="M-1e308 0 L1e308 0"/></g></svg>"#;
    let ovf_out = run_preflight(&["-", "--format", "json"], ovf_svg);
    assert_eq!(ovf_out.status.code(), Some(2));
    let ovf_rep = parse_json(&ovf_out);
    assert!(
        ovf_rep["errors"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["code"] == "E_INVALID_COORD")
    );

    // 3. Plotter hazard traps: unconverted text, embedded raster, viewBox mismatch, implicit fill, bed bounds.
    let traps = [
        (
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="100mm" viewBox="0 0 100 100"><text x="10" y="20">hi</text></svg>"#,
            "E_UNCONVERTED_TEXT",
        ),
        (
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="100mm" viewBox="0 0 100 100"><image href="a.png" width="10" height="10"/></svg>"#,
            "E_EMBEDDED_RASTER",
        ),
        (
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="50mm" viewBox="0 0 100 100"><g fill="none"><path d="M5 5 L20 20"/></g></svg>"#,
            "E_VIEWBOX_SCALE_MISMATCH",
        ),
        (
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="100mm" viewBox="0 0 100 100"><g fill="none" transform="translate(220,0)"><path d="M0 0 L10 10"/></g></svg>"#,
            "E_BED_BOUNDS",
        ),
    ];
    for (svg, code) in traps {
        let out = run_preflight(
            &["-", "--bed-mm", "210x297", "--format", "json"],
            svg.as_bytes(),
        );
        assert_eq!(out.status.code(), Some(2), "expected fail for {code}");
        assert!(
            parse_json(&out)["errors"]
                .as_array()
                .unwrap()
                .iter()
                .any(|e| e["code"] == code),
            "missing {code} in {}",
            String::from_utf8_lossy(&out.stdout)
        );
    }

    // Implicit black fill (missing `fill="none"`): warning in default mode, fail under `--strict`.
    let filled = br#"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="100mm" viewBox="0 0 100 100"><path d="M10 10 H40 V40 Z"/></svg>"#;
    let fill_warn = run_preflight(&["-", "--format", "json"], filled);
    assert_eq!(fill_warn.status.code(), Some(0));
    assert!(
        parse_json(&fill_warn)["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["code"] == "W_FILLED_SHAPE")
    );
    let fill_strict = run_preflight(&["-", "--strict", "--format", "json"], filled);
    assert_eq!(fill_strict.status.code(), Some(2));

    // Arc + quadratic/cubic Bezier + summary file output (`-o`).
    let curves = br##"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="100mm" viewBox="0 0 100 100"><g fill="none" stroke="#111"><path d="M10 20 C20 5 40 5 50 20 S70 35 80 20 Q85 10 90 25 T95 30 A10 10 0 0 1 75 40 Z"/></g></svg>"##;
    let tmp = tempfile::tempdir().unwrap();
    let report_path = tmp.path().join("svg_report.txt");
    let curv_out = run_preflight(
        &[
            "-",
            "--strict",
            "--format",
            "summary",
            "-o",
            report_path.to_str().unwrap(),
        ],
        curves,
    );
    assert_eq!(curv_out.status.code(), Some(0));
    assert!(
        fs::read_to_string(&report_path)
            .unwrap()
            .contains("SVG Preflight: PASS")
    );
}

#[test]
fn dxf_preflight_verifies_panache_r12_exports_and_catches_cad_hazards() {
    let script = repo_root().join("examples/plotter/plotter_dxf_preflight.py");
    assert!(script.is_file(), "missing {}", script.display());
    let bin = env!("CARGO_BIN_EXE_panache-plot");
    let font = repo_root().join("assets/font_assets/霞鹜文楷.ttf");

    let run_panache = |args: &[&str], stdin_text: &str| {
        let mut child = Command::new(bin)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn panache-plot");
        child
            .stdin
            .as_mut()
            .unwrap()
            .write_all(stdin_text.as_bytes())
            .unwrap();
        let out = child.wait_with_output().unwrap();
        assert!(
            out.status.success(),
            "panache-plot {args:?} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        out.stdout
    };

    let run_preflight = |args: &[&str], input: &[u8]| {
        let mut child = Command::new("python3")
            .env("PYTHONUTF8", "1")
            .env("PYTHONIOENCODING", "utf-8")
            .arg(&script)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn plotter_dxf_preflight.py");
        child.stdin.as_mut().unwrap().write_all(input).unwrap();
        let out = child.wait_with_output().unwrap();
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(
            !stderr.contains("Traceback"),
            "unexpected Python traceback: {stderr}"
        );
        out
    };
    let parse_json = |out: &std::process::Output| -> Value {
        serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
            panic!(
                "invalid JSON ({e}): stdout={} stderr={}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            )
        })
    };

    let sample = "春眠不觉晓\n\\textcolor{red}{E = mc^2}";
    let font_s = font.to_str().unwrap();

    // 1. Calibration sheet A5 DXF R12 passes `--require-r12 --require-mm-units --strict`.
    let cal_dxf = run_panache(&["--calibration", "--paper", "a5", "-f", "dxf"], "");
    let cal_pf = run_preflight(
        &[
            "-",
            "--bed-mm",
            "148,210",
            "--require-r12",
            "--require-mm-units",
            "--strict",
            "--format",
            "json",
        ],
        &cal_dxf,
    );
    assert_eq!(
        cal_pf.status.code(),
        Some(0),
        "calibration dxf failed: {}",
        String::from_utf8_lossy(&cal_pf.stdout)
    );
    let cal_rep = parse_json(&cal_pf);
    assert_eq!(cal_rep["ok"], true);
    assert_eq!(cal_rep["is_r12"], true);
    assert_eq!(cal_rep["metric_mm_units"], true);
    assert_eq!(cal_rep["errors"].as_array().unwrap().len(), 0);
    assert_eq!(cal_rep["warnings"].as_array().unwrap().len(), 0);

    // 2. Multi-color A5 `--grid --dxf-guides`: skips `0_GUIDE` by default, includes with `--include-guide-layer`.
    let grid_dxf = run_panache(
        &[
            "--font",
            font_s,
            "--paper",
            "a5",
            "-f",
            "dxf",
            "--dxf-guides",
            "--grid",
            "--grid-cell-mm",
            "8",
            "--margin-mm",
            "14",
            "--seed",
            "7",
        ],
        sample,
    );
    let grid_pf = run_preflight(
        &[
            "-",
            "--bed-mm",
            "148,210",
            "--require-r12",
            "--require-mm-units",
            "--strict",
            "--format",
            "json",
        ],
        &grid_dxf,
    );
    assert_eq!(grid_pf.status.code(), Some(0));
    let grid_rep = parse_json(&grid_pf);
    assert_eq!(grid_rep["pen_layers"].as_array().unwrap().len(), 2);
    assert!(
        grid_rep["skipped_layers"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v == "0_GUIDE")
    );
    let ink_strokes = grid_rep["stroke_count"].as_u64().unwrap();

    let grid_inc_pf = run_preflight(
        &[
            "-",
            "--bed-mm",
            "148,210",
            "--require-r12",
            "--require-mm-units",
            "--include-guide-layer",
            "--strict",
            "--format",
            "json",
        ],
        &grid_dxf,
    );
    assert_eq!(grid_inc_pf.status.code(), Some(0));
    let grid_inc_rep = parse_json(&grid_inc_pf);
    assert!(grid_inc_rep["stroke_count"].as_u64().unwrap() > ink_strokes);
    assert!(
        grid_inc_rep["skipped_layers"]
            .as_array()
            .unwrap()
            .is_empty()
    );

    // 3. Subdivided + top-left origin export passes `--strict`.
    let sub_dxf = run_panache(
        &[
            "--font",
            font_s,
            "--paper",
            "a5",
            "-f",
            "dxf",
            "--max-segment-mm",
            "2.5",
            "--origin",
            "top-left",
            "--seed",
            "7",
        ],
        sample,
    );
    let sub_pf = run_preflight(
        &[
            "-",
            "--bed-mm",
            "148,210",
            "--require-r12",
            "--require-mm-units",
            "--strict",
            "--format",
            "json",
        ],
        &sub_dxf,
    );
    assert_eq!(sub_pf.status.code(), Some(0));

    // 4. `--out-dir` + `--pen-layers -f dxf --dxf-guides`: every per-pen DXF passes `--strict`.
    let tmp = tempfile::tempdir().unwrap();
    let batch_dir = tmp.path().join("dxf_layers");
    let _ = run_panache(
        &[
            "--font",
            font_s,
            "--paper",
            "a5",
            "-f",
            "dxf",
            "--dxf-guides",
            "--out-dir",
            batch_dir.to_str().unwrap(),
            "--pen-layers",
            "--seed",
            "7",
        ],
        sample,
    );
    let mut pen_dxf_count = 0usize;
    for entry in fs::read_dir(&batch_dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().and_then(|e| e.to_str()) == Some("dxf") {
            pen_dxf_count += 1;
            let pf = Command::new("python3")
                .arg(&script)
                .args([
                    path.to_str().unwrap(),
                    "--bed-mm",
                    "148,210",
                    "--require-r12",
                    "--require-mm-units",
                    "--strict",
                    "--format",
                    "json",
                ])
                .output()
                .unwrap();
            assert_eq!(
                pf.status.code(),
                Some(0),
                "per-pen DXF {} failed: {}",
                path.display(),
                String::from_utf8_lossy(&pf.stdout)
            );
        }
    }
    assert!(pen_dxf_count >= 2);

    // 5. CAD & adversarial hazards (all exit 2, zero Python traceback).
    let valid_hdr = "  0\nSECTION\n  2\nHEADER\n  9\n$ACADVER\n  1\nAC1009\n  9\n$INSUNITS\n 70\n4\n  9\n$MEASUREMENT\n 70\n1\n  0\nENDSEC\n";
    let wrap_ent = |body: &str, hdr: &str| -> Vec<u8> {
        format!("{hdr}  0\nSECTION\n  2\nENTITIES\n{body}  0\nENDSEC\n  0\nEOF\n").into_bytes()
    };

    let huge_coord = wrap_ent(
        &format!(
            "  0\nLINE\n  8\n0\n 10\n{}\n 20\n1\n 11\n5\n 21\n5\n",
            "9".repeat(5000)
        ),
        valid_hdr,
    );
    let huge_code = format!("{}\nSECTION\n  0\nEOF\n", "9".repeat(5000)).into_bytes();
    let ovf_line = wrap_ent(
        "  0\nLINE\n  8\n0\n 10\n-1e308\n 20\n0\n 11\n1e308\n 21\n0\n",
        valid_hdr,
    );
    let inch_hdr = "  0\nSECTION\n  2\nHEADER\n  9\n$ACADVER\n  1\nAC1009\n  9\n$INSUNITS\n 70\n1\n  9\n$MEASUREMENT\n 70\n0\n  0\nENDSEC\n";
    let bad_aci = format!(
        "{valid_hdr}  0\nSECTION\n  2\nTABLES\n  0\nTABLE\n  2\nLAYER\n  0\nLAYER\n  2\nBAD\n 62\n999\n  0\nENDTAB\n  0\nENDSEC\n  0\nSECTION\n  2\nENTITIES\n  0\nENDSEC\n  0\nEOF\n"
    )
    .into_bytes();

    let err_cases: &[(&[&str], Vec<u8>, &str)] = &[
        (
            &["-", "--format", "json"],
            b"AutoCAD Binary DXF\r\n\x1a\x00".to_vec(),
            "E_BINARY_DXF",
        ),
        (
            &["-", "--format", "json"],
            b"  0\nSECTION\n  2\n".to_vec(),
            "E_ODD_PAIR_STREAM",
        ),
        (
            &["-", "--format", "json"],
            b"  0\nSECTION\n  2\nHEADER\n  0\nENDSEC\n".to_vec(),
            "E_MISSING_EOF",
        ),
        (
            &["-", "--format", "json"],
            wrap_ent(
                "  0\nPOLYLINE\n  8\n0\n 66\n1\n  0\nVERTEX\n  8\n0\n 10\n1\n 20\n1\n  0\nVERTEX\n  8\n0\n 10\n5\n 20\n5\n",
                valid_hdr,
            ),
            "E_UNCLOSED_POLYLINE",
        ),
        (
            &["-", "--require-r12", "--format", "json"],
            wrap_ent(
                "  0\nLINE\n100\nAcDbEntity\n  8\n0\n 10\n1\n 20\n1\n 11\n5\n 21\n5\n",
                valid_hdr,
            ),
            "E_R12_VIOLATION",
        ),
        (
            &["-", "--require-r12", "--format", "json"],
            wrap_ent(
                "  0\nLWPOLYLINE\n  8\n0\n 90\n2\n 10\n1\n 20\n1\n 10\n5\n 20\n5\n",
                valid_hdr,
            ),
            "E_R12_VIOLATION",
        ),
        (
            &["-", "--require-r12", "--format", "json"],
            wrap_ent("  0\nSPLINE\n  8\n0\n", valid_hdr),
            "E_R12_VIOLATION",
        ),
        (
            &["-", "--format", "json"],
            wrap_ent("  0\nTEXT\n  8\n0\n 10\n1\n 20\n1\n  1\nhi\n", valid_hdr),
            "E_UNCONVERTED_TEXT",
        ),
        (
            &["-", "--require-mm-units", "--format", "json"],
            wrap_ent(
                "  0\nLINE\n  8\n0\n 10\n1\n 20\n1\n 11\n5\n 21\n5\n",
                inch_hdr,
            ),
            "E_NON_MM_UNITS",
        ),
        (&["-", "--format", "json"], bad_aci, "E_INVALID_ACI"),
        (
            &["-", "--bed-mm", "148,210", "--format", "json"],
            wrap_ent(
                "  0\nLINE\n  8\n0\n 10\n1\n 20\n1\n 11\n300\n 21\n5\n",
                valid_hdr,
            ),
            "E_BED_BOUNDS",
        ),
        (&["-", "--format", "json"], huge_coord, "E_INVALID_COORD"),
        (
            &["-", "--format", "json"],
            huge_code,
            "E_INVALID_GROUP_CODE",
        ),
        (&["-", "--format", "json"], ovf_line, "E_INVALID_COORD"),
    ];
    for (args, payload, expected) in err_cases {
        let out = run_preflight(args, payload);
        assert_eq!(
            out.status.code(),
            Some(2),
            "expected exit 2 for {expected}, stdout={}",
            String::from_utf8_lossy(&out.stdout)
        );
        assert!(
            parse_json(&out)["errors"]
                .as_array()
                .unwrap()
                .iter()
                .any(|e| e["code"] == *expected),
            "missing {expected} in {}",
            String::from_utf8_lossy(&out.stdout)
        );
    }

    // Warning semantics: non-mm units without flag, turned-off negative ACI layer, `-0.0000` under `--strict`.
    let inch_warn = run_preflight(
        &["-", "--format", "json"],
        &wrap_ent(
            "  0\nLINE\n  8\n0\n 10\n1\n 20\n1\n 11\n5\n 21\n5\n",
            inch_hdr,
        ),
    );
    assert_eq!(inch_warn.status.code(), Some(0));
    assert!(
        parse_json(&inch_warn)["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["code"] == "W_NON_MM_UNITS")
    );

    let off_layer = format!(
        "{valid_hdr}  0\nSECTION\n  2\nTABLES\n  0\nTABLE\n  2\nLAYER\n  0\nLAYER\n  2\nOFFL\n 62\n-1\n  0\nENDTAB\n  0\nENDSEC\n  0\nSECTION\n  2\nENTITIES\n  0\nLINE\n  8\noffL\n 10\n1\n 20\n1\n 11\n5\n 21\n5\n  0\nENDSEC\n  0\nEOF\n"
    );
    let off_out = run_preflight(&["-", "--format", "json"], off_layer.as_bytes());
    assert_eq!(off_out.status.code(), Some(0));
    let off_rep = parse_json(&off_out);
    assert_eq!(off_rep["stroke_count"], 0);
    assert!(
        off_rep["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["code"] == "W_EMPTY_PLOT")
    );

    let neg_zero = wrap_ent(
        "  0\nLINE\n  8\n0\n 10\n-0.0000\n 20\n1\n 11\n5\n 21\n5\n",
        valid_hdr,
    );
    let nz_strict = run_preflight(&["-", "--strict", "--format", "json"], &neg_zero);
    assert_eq!(nz_strict.status.code(), Some(2));
    assert!(
        parse_json(&nz_strict)["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["code"] == "W_NEGATIVE_ZERO")
    );

    // Invalid `--draw-mm-s 0` fails cleanly with exit 2.
    let bad_speed = run_preflight(&["-", "--draw-mm-s", "0"], &cal_dxf);
    assert_eq!(bad_speed.status.code(), Some(2));

    // Bulge polyline + CIRCLE + ARC + summary file output (`-o`).
    let shapes = wrap_ent(
        "  0\nPOLYLINE\n  8\n0\n 66\n1\n 70\n0\n  0\nVERTEX\n  8\n0\n 10\n10\n 20\n10\n 42\n1.0\n  0\nVERTEX\n  8\n0\n 10\n20\n 20\n10\n  0\nSEQEND\n  8\n0\n  0\nCIRCLE\n  8\n0\n 10\n40\n 20\n40\n 40\n5\n  0\nARC\n  8\n0\n 10\n60\n 20\n40\n 40\n5\n 50\n0\n 51\n90\n",
        valid_hdr,
    );
    let report_path = tmp.path().join("dxf_report.txt");
    let shape_out = run_preflight(
        &[
            "-",
            "--strict",
            "--format",
            "summary",
            "-o",
            report_path.to_str().unwrap(),
        ],
        &shapes,
    );
    assert_eq!(shape_out.status.code(), Some(0));
    assert!(
        fs::read_to_string(&report_path)
            .unwrap()
            .contains("DXF Preflight: PASS")
    );

    // Audit regressions: unclosed SECTION, orphan SEQEND, cross-turn ARC (`500 -> 0`),
    // case-folded layer aggregation, and invalid UTF-8 bytes.
    let unclosed_sec = b"  0\nSECTION\n  2\nHEADER\n  9\n$ACADVER\n  1\nAC1009\n  0\nEOF\n";
    let us_out = run_preflight(&["-", "--format", "json"], unclosed_sec);
    assert_eq!(us_out.status.code(), Some(2));
    assert!(
        parse_json(&us_out)["errors"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["code"] == "E_UNCLOSED_SECTION")
    );

    let orphan_seq = wrap_ent("  0\nSEQEND\n  8\n0\n", valid_hdr);
    let os_out = run_preflight(&["-", "--format", "json"], &orphan_seq);
    assert_eq!(os_out.status.code(), Some(2));
    assert!(
        parse_json(&os_out)["errors"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["code"] == "E_UNCLOSED_POLYLINE")
    );

    let cross_arc = wrap_ent(
        "  0\nARC\n  8\nPEN_1\n 10\n40\n 20\n40\n 40\n5\n 50\n500\n 51\n0\n  0\nLINE\n  8\npen_1\n 10\n10\n 20\n10\n 11\n20\n 21\n10\n",
        valid_hdr,
    );
    let ca_out = run_preflight(&["-", "--format", "json"], &cross_arc);
    assert_eq!(ca_out.status.code(), Some(0));
    let ca_rep = parse_json(&ca_out);
    assert_eq!(ca_rep["stroke_count"], 2);
    assert_eq!(ca_rep["pen_layers"].as_array().unwrap().len(), 1);

    let bad_utf8 = run_preflight(&["-"], &[0xff, 0xfe]);
    assert_eq!(bad_utf8.status.code(), Some(2));
}

#[test]
fn json_and_wsproj_preflight_verifies_panache_exports_and_catches_schema_leaks() {
    let script = repo_root().join("examples/plotter/plotter_json_preflight.py");
    assert!(script.is_file(), "missing {}", script.display());
    let bin = env!("CARGO_BIN_EXE_panache-plot");
    let font = repo_root().join("assets/font_assets/霞鹜文楷.ttf");
    let font_s = font.to_str().unwrap();

    let run_panache = |args: &[&str], stdin_text: &str| {
        let mut child = Command::new(bin)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn panache-plot");
        child
            .stdin
            .as_mut()
            .unwrap()
            .write_all(stdin_text.as_bytes())
            .unwrap();
        let out = child.wait_with_output().unwrap();
        assert!(
            out.status.success(),
            "panache-plot {args:?} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        out.stdout
    };

    let run_pf = |args: &[&str], input: &[u8]| {
        let mut child = Command::new("python3")
            .env("PYTHONUTF8", "1")
            .env("PYTHONIOENCODING", "utf-8")
            .arg(&script)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn plotter_json_preflight.py");
        child.stdin.as_mut().unwrap().write_all(input).unwrap();
        let out = child.wait_with_output().unwrap();
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(
            !stderr.contains("Traceback"),
            "unexpected Python traceback: {stderr}"
        );
        out
    };
    let parse_json = |out: &std::process::Output| -> Value {
        serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
            panic!(
                "invalid JSON ({e}): stdout={} stderr={}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            )
        })
    };

    let sample = "春眠不觉晓\n\\textcolor{red}{E = mc^2}";

    // 1. Real Panache `.plotter.json` exports (calibration, grid multi-color, max-segment, stroke-range).
    let cal_json = run_panache(&["--calibration", "--paper", "a5", "-f", "json"], "");
    let cal_out = run_pf(
        &["-", "--bed-mm", "148,210", "--strict", "--format", "json"],
        &cal_json,
    );
    assert_eq!(
        cal_out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&cal_out.stdout)
    );
    let cal_rep = parse_json(&cal_out);
    assert_eq!(cal_rep["kind"], "plotter-json");
    assert_eq!(cal_rep["stroke_count"], 102);
    assert_eq!(cal_rep["air_hotspots"].as_array().unwrap().len(), 5);
    assert!(
        cal_rep["air_hotspots"][0]["resume_flag"]
            .as_str()
            .unwrap()
            .starts_with("--stroke-range ")
    );

    let grid_json = run_panache(
        &[
            "--font",
            font_s,
            "--paper",
            "a5",
            "-f",
            "json",
            "--grid",
            "--grid-cell-mm",
            "8",
            "--margin-mm",
            "14",
            "--seed",
            "7",
        ],
        sample,
    );
    let grid_out = run_pf(
        &["-", "--bed-mm", "148,210", "--strict", "--format", "json"],
        &grid_json,
    );
    assert_eq!(
        grid_out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&grid_out.stdout)
    );
    assert_eq!(parse_json(&grid_out)["pens"].as_array().unwrap().len(), 2);

    let sub_json = run_panache(
        &[
            "--font",
            font_s,
            "--paper",
            "a5",
            "-f",
            "json",
            "--max-segment-mm",
            "2.5",
            "--seed",
            "7",
        ],
        sample,
    );
    let sub_out = run_pf(
        &["-", "--bed-mm", "148,210", "--strict", "--format", "json"],
        &sub_json,
    );
    assert_eq!(
        sub_out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&sub_out.stdout)
    );

    let rng_json = run_panache(
        &[
            "--font",
            font_s,
            "--paper",
            "a5",
            "-f",
            "json",
            "--stroke-range",
            "10..30",
            "--seed",
            "7",
        ],
        sample,
    );
    let rng_out = run_pf(
        &["-", "--bed-mm", "148,210", "--strict", "--format", "json"],
        &rng_json,
    );
    assert_eq!(
        rng_out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&rng_out.stdout)
    );
    assert_eq!(parse_json(&rng_out)["stroke_count"], 21);

    // 2. Real Panache `.wsproj` exports (single-page, grid keeping guide.style="lines", multi-page).
    let single_ws = run_panache(
        &[
            "--font", font_s, "--paper", "a5", "-f", "wsproj", "--seed", "7",
        ],
        sample,
    );
    let sw_out = run_pf(
        &["-", "--bed-mm", "148,210", "--strict", "--format", "json"],
        &single_ws,
    );
    assert_eq!(
        sw_out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&sw_out.stdout)
    );
    assert_eq!(parse_json(&sw_out)["kind"], "wsproj");

    let grid_ws = run_panache(
        &[
            "--font",
            font_s,
            "--paper",
            "a5",
            "-f",
            "wsproj",
            "--grid",
            "--grid-cell-mm",
            "8",
            "--margin-mm",
            "14",
            "--seed",
            "7",
        ],
        sample,
    );
    let gw_out = run_pf(
        &["-", "--bed-mm", "148,210", "--strict", "--format", "json"],
        &grid_ws,
    );
    assert_eq!(
        gw_out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&gw_out.stdout)
    );

    let multi_ws = run_panache(
        &[
            "--font",
            font_s,
            "--paper",
            "a5",
            "-f",
            "wsproj",
            "--all-pages",
            "--seed",
            "7",
        ],
        "第一页\n---\n第二页",
    );
    let mw_out = run_pf(
        &["-", "--bed-mm", "148,210", "--strict", "--format", "json"],
        &multi_ws,
    );
    assert_eq!(
        mw_out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&mw_out.stdout)
    );
    assert_eq!(parse_json(&mw_out)["page_count"], 2);

    // Summary mode + `-o` file output smoke check.
    let tmp_dir = tempfile::tempdir().unwrap();
    let out_file = tmp_dir.path().join("summary.txt");
    let sum_out = run_pf(
        &["-", "--bed-mm", "148,210", "-o", out_file.to_str().unwrap()],
        &cal_json,
    );
    assert_eq!(sum_out.status.code(), Some(0));
    let sum_txt = std::fs::read_to_string(&out_file).unwrap();
    assert!(sum_txt.contains("Status: PASS") && sum_txt.contains("--stroke-range "));

    // 3. Adversarial, schema-leak, and privacy-leak traps (all exit 2, zero Traceback).
    let mut leak_stroke: Value = serde_json::from_slice(&single_ws).unwrap();
    leak_stroke["doc"]["objects"][0]["strokes"][0]["pressure"] = serde_json::json!([0.5, 0.8]);
    leak_stroke["doc"]["objects"][0]["strokes"][0]["color"] = serde_json::json!("#000000");

    let mut leak_grid: Value = serde_json::from_slice(&grid_ws).unwrap();
    leak_grid["doc"]["page"]["guide"]["style"] = serde_json::json!("grid");
    leak_grid["doc"]["page"]["guide"]["ruling_x_mm"] = serde_json::json!([14.0, 22.0]);

    let mut leak_priv: Value = serde_json::from_slice(&single_ws).unwrap();
    leak_priv["metadata"]["serial_port"] = serde_json::json!("/dev/ttyUSB0");
    leak_priv["metadata"]["font_path"] = serde_json::json!("/tmp/secret.ttf");

    let mut press_mismatch: Value = serde_json::from_slice(&cal_json).unwrap();
    press_mismatch["pages"][0]["blocks"][0]["strokes"][0]["pressure"] = serde_json::json!([0.5]);

    let mut pen_mismatch: Value = serde_json::from_slice(&cal_json).unwrap();
    pen_mismatch["pages"][0]["blocks"][0]["strokes"][0]["color"] = serde_json::json!("#ff0000");

    let mut stats_tamper: Value = serde_json::from_slice(&cal_json).unwrap();
    stats_tamper["pages"][0]["stats"]["pen_down_mm"] = serde_json::json!(9999.0);

    let mut bool_ver: Value = serde_json::from_slice(&cal_json).unwrap();
    bool_ver["version"] = serde_json::json!(true);

    let mut bed_over: Value = serde_json::from_slice(&cal_json).unwrap();
    bed_over["pages"][0]["blocks"][0]["strokes"][0]["pts"][0][0] = serde_json::json!(250.0);

    let mut camel_priv: Value = serde_json::from_slice(&single_ws).unwrap();
    camel_priv["metadata"]["serialPort"] = serde_json::json!("/dev/ttyUSB0");

    let mut cross_src: Value = serde_json::from_slice(&single_ws).unwrap();
    let obj0 = cross_src["doc"]["objects"][0].clone();
    let mut obj1 = obj0.clone();
    obj1["source"]["data"] = serde_json::json!({"note": "extra"});
    let mut obj0_priv = obj0;
    obj0_priv["source"]["data"] = serde_json::json!({"fontPath": "/tmp/a.ttf"});
    cross_src["doc"]["objects"] = serde_json::json!([obj0_priv, obj1]);

    let mut bad_meta_order: Value = serde_json::from_slice(&multi_ws).unwrap();
    bad_meta_order["metadata"]["panache"]["pages"][0]["page"] = serde_json::json!(2);
    bad_meta_order["metadata"]["panache"]["pages"][1]["page"] = serde_json::json!(1);

    let mut dup_page_num: Value = serde_json::from_slice(&cal_json).unwrap();
    let pg0 = dup_page_num["pages"][0].clone();
    dup_page_num["pages"] = serde_json::json!([pg0.clone(), pg0]);

    let deep_nest = format!("{}{}", "[".repeat(1500), "]".repeat(1500));
    let huge_int = format!("{{\"x\":{}}}", "9".repeat(5000));

    let traps: Vec<(&str, Vec<u8>, &[&str], &str)> = vec![
        (
            "wsproj stroke leak",
            serde_json::to_vec(&leak_stroke).unwrap(),
            &["-"],
            "E_WSPROJ_SCHEMA_LEAK",
        ),
        (
            "wsproj grid leak",
            serde_json::to_vec(&leak_grid).unwrap(),
            &["-"],
            "E_WSPROJ_SCHEMA_LEAK",
        ),
        (
            "wsproj privacy leak",
            serde_json::to_vec(&leak_priv).unwrap(),
            &["-"],
            "E_WSPROJ_PRIVACY_LEAK",
        ),
        (
            "wsproj camelCase privacy",
            serde_json::to_vec(&camel_priv).unwrap(),
            &["-"],
            "E_WSPROJ_PRIVACY_LEAK",
        ),
        (
            "wsproj source.data isolated",
            serde_json::to_vec(&cross_src).unwrap(),
            &["-"],
            "E_WSPROJ_SCHEMA_LEAK",
        ),
        (
            "wsproj meta page order",
            serde_json::to_vec(&bad_meta_order).unwrap(),
            &["-"],
            "E_STATS_MISMATCH",
        ),
        (
            "plotter duplicate page num",
            serde_json::to_vec(&dup_page_num).unwrap(),
            &["-"],
            "E_INVALID_PAGES",
        ),
        (
            "pressure mismatch",
            serde_json::to_vec(&press_mismatch).unwrap(),
            &["-"],
            "E_PRESSURE_MISMATCH",
        ),
        (
            "pen color mismatch",
            serde_json::to_vec(&pen_mismatch).unwrap(),
            &["-"],
            "E_PEN_INDEX_MISMATCH",
        ),
        (
            "stats tamper",
            serde_json::to_vec(&stats_tamper).unwrap(),
            &["-"],
            "E_STATS_MISMATCH",
        ),
        (
            "bool as version int",
            serde_json::to_vec(&bool_ver).unwrap(),
            &["-"],
            "E_SCHEMA_HEADER",
        ),
        (
            "bed bounds overflow",
            serde_json::to_vec(&bed_over).unwrap(),
            &["-", "--bed-mm", "148,210"],
            "E_BED_BOUNDS",
        ),
        (
            "NaN constant",
            br#"{"format":"panache-plotter","version":NaN}"#.to_vec(),
            &["-"],
            "E_NON_FINITE_NUMBER",
        ),
        (
            "duplicate key",
            br#"{"format":"panache-plotter","version":1,"version":2}"#.to_vec(),
            &["-"],
            "E_JSON_SYNTAX",
        ),
        (
            "deep nesting",
            deep_nest.into_bytes(),
            &["-"],
            "E_JSON_DEPTH",
        ),
        (
            "oversized 5000-digit int",
            huge_int.into_bytes(),
            &["-"],
            "E_JSON_SYNTAX",
        ),
        ("invalid utf8", vec![0xff, 0xfe], &["-"], "E_INVALID_UTF8"),
    ];
    for (label, payload, extra, expected) in traps {
        let mut args = extra.to_vec();
        args.extend_from_slice(&["--format", "json"]);
        let out = run_pf(&args, &payload);
        assert_eq!(
            out.status.code(),
            Some(2),
            "{label}: expected rc=2, got {:?}",
            out.status.code()
        );
        let rep = parse_json(&out);
        let codes: Vec<&str> = rep["errors"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e["code"].as_str().unwrap())
            .collect();
        assert!(
            codes.contains(&expected),
            "{label}: missing {expected} in {codes:?}"
        );
    }

    // Missing file exits 1 cleanly.
    let miss = Command::new("python3")
        .arg(&script)
        .arg(tmp_dir.path().join("does-not-exist.json"))
        .output()
        .unwrap();
    assert_eq!(miss.status.code(), Some(1));
}

#[test]
fn bundle_preflight_verifies_out_dir_exports_and_catches_security_and_manifest_traps() {
    let bin = env!("CARGO_BIN_EXE_panache-plot");
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let script = root.join("examples/plotter/plotter_bundle_preflight.py");
    let font = root.join("assets/font_assets/霞鹜文楷.ttf");
    let tmp_dir = tempfile::tempdir().unwrap();
    let sample = "Hello \\textcolor{red}{AB}\n---\nPage 2 \\textcolor{blue}{CD}\n";

    let export_bundle = |name: &str, extra: &[&str]| -> PathBuf {
        let out_dir = tmp_dir.path().join(name);
        let mut child = Command::new(bin)
            .args([
                "--font",
                font.to_str().unwrap(),
                "--seed",
                "7",
                "--out-dir",
                out_dir.to_str().unwrap(),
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
            .write_all(sample.as_bytes())
            .unwrap();
        let out = child.wait_with_output().unwrap();
        assert!(
            out.status.success(),
            "panache-plot {name} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        out_dir
    };

    let run_pf = |dir: &Path, extra: &[&str]| -> std::process::Output {
        Command::new("python3")
            .arg(&script)
            .arg(dir)
            .args(extra)
            .output()
            .unwrap()
    };

    let parse_json = |out: &std::process::Output| -> Value {
        serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
            panic!(
                "invalid json: {e}\nstdout={}\nstderr={}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            )
        })
    };

    // 1. All 8 real `--out-dir` bundle exports pass `--strict` cleanly.
    let real_cases: Vec<(&str, Vec<&str>, usize)> = vec![
        (
            "gcode-pen-layers",
            vec![
                "-f",
                "gcode",
                "--pen-layers",
                "--profile",
                "eleksdraw-servo",
                "--all-pages",
            ],
            4,
        ),
        (
            "hpgl-hp7475a",
            vec!["-f", "hpgl", "--profile", "hp7475a", "--all-pages"],
            2,
        ),
        (
            "svg-axidraw-layers",
            vec![
                "-f",
                "svg",
                "--svg-grouping",
                "axidraw",
                "--pen-layers",
                "--all-pages",
            ],
            4,
        ),
        (
            "dxf-guides",
            vec!["-f", "dxf", "--dxf-guides", "--all-pages"],
            2,
        ),
        ("json", vec!["-f", "json", "--all-pages"], 1),
        ("wsproj", vec!["-f", "wsproj", "--all-pages"], 1),
        ("html", vec!["-f", "html", "--all-pages"], 1),
        ("frame-gcode", vec!["-f", "frame-gcode", "--all-pages"], 2),
    ];
    for (name, flags, expected_files) in &real_cases {
        let dir = export_bundle(name, flags);
        let out = run_pf(&dir, &["--strict", "--format", "json"]);
        assert_eq!(
            out.status.code(),
            Some(0),
            "{name}: expected rc=0, stdout={} stderr={}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        let rep = parse_json(&out);
        assert_eq!(rep["ok"], Value::Bool(true), "{name}: {rep}");
        assert_eq!(
            rep["files_checked"],
            Value::from(*expected_files as u64),
            "{name}"
        );
        assert_eq!(rep["error_count"], Value::from(0));
        assert_eq!(rep["warning_count"], Value::from(0));
    }

    // Verify summary format on a clean bundle.
    let sum_out = run_pf(&tmp_dir.path().join("json"), &["--strict"]);
    assert_eq!(sum_out.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&sum_out.stdout).contains("Status: PASS"));

    let assert_trap =
        |label: &str, dir: &Path, extra: &[&str], expected_code: &str, is_warn: bool| {
            let mut args = extra.to_vec();
            args.extend_from_slice(&["--format", "json"]);
            let out = run_pf(dir, &args);
            assert_eq!(
                out.status.code(),
                Some(2),
                "{label}: expected rc=2, got {:?}\nstdout={}\nstderr={}",
                out.status.code(),
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            );
            let rep = parse_json(&out);
            let bucket = if is_warn { "warnings" } else { "errors" };
            let codes: Vec<&str> = rep[bucket]
                .as_array()
                .unwrap()
                .iter()
                .map(|e| e["code"].as_str().unwrap())
                .collect();
            assert!(
                codes.contains(&expected_code),
                "{label}: missing {expected_code} in {bucket}={codes:?}"
            );
        };

    // Helper to copy a clean bundle for mutation.
    let clone_dir = |src: &str, dst: &str| -> PathBuf {
        let s = tmp_dir.path().join(src);
        let d = tmp_dir.path().join(dst);
        fs::create_dir_all(&d).unwrap();
        for ent in fs::read_dir(&s).unwrap() {
            let ent = ent.unwrap();
            fs::copy(ent.path(), d.join(ent.file_name())).unwrap();
        }
        d
    };

    // Trap 1: Path traversal in manifest.json.
    {
        let d = clone_dir("dxf-guides", "trap-traversal");
        let mp = d.join("manifest.json");
        let mut m: Value = serde_json::from_slice(&fs::read(&mp).unwrap()).unwrap();
        m["files"][0]["file"] = Value::from("../evil.dxf");
        fs::write(&mp, serde_json::to_vec_pretty(&m).unwrap()).unwrap();
        assert_trap("traversal", &d, &["--strict"], "E_UNSAFE_PATH", false);
    }

    // Trap 2: Symlinked child file pointing outside bundle.
    #[cfg(unix)]
    {
        let outside = tmp_dir.path().join("outside-target.dxf");
        let d = clone_dir("dxf-guides", "trap-symlink-child");
        fs::copy(d.join("page-001.dxf"), &outside).unwrap();
        fs::remove_file(d.join("page-001.dxf")).unwrap();
        std::os::unix::fs::symlink(&outside, d.join("page-001.dxf")).unwrap();
        assert_trap("symlink child", &d, &["--strict"], "E_UNSAFE_PATH", false);
    }

    // Trap 3: Symlinked manifest.json.
    #[cfg(unix)]
    {
        let outside_m = tmp_dir.path().join("outside-manifest.json");
        let d = clone_dir("dxf-guides", "trap-symlink-manifest");
        fs::copy(d.join("manifest.json"), &outside_m).unwrap();
        fs::remove_file(d.join("manifest.json")).unwrap();
        std::os::unix::fs::symlink(&outside_m, d.join("manifest.json")).unwrap();
        assert_trap(
            "symlink manifest",
            &d,
            &["--strict"],
            "E_UNSAFE_PATH",
            false,
        );
    }

    // Trap 4: Missing listed file.
    {
        let d = clone_dir("dxf-guides", "trap-missing");
        fs::remove_file(d.join("page-002.dxf")).unwrap();
        assert_trap("missing file", &d, &["--strict"], "E_MISSING_FILE", false);
    }

    // Trap 5: Empty 0-byte listed file.
    {
        let d = clone_dir("dxf-guides", "trap-empty");
        fs::write(d.join("page-001.dxf"), b"").unwrap();
        assert_trap("empty file", &d, &["--strict"], "E_EMPTY_FILE", false);
    }

    // Trap 6: Unlisted extra file under --strict (and allowed with --allow-extra-files).
    {
        let d = clone_dir("dxf-guides", "trap-unlisted");
        fs::write(d.join("stray.txt"), b"hello").unwrap();
        assert_trap(
            "unlisted strict",
            &d,
            &["--strict"],
            "W_UNLISTED_FILE",
            true,
        );
        let ok_extra = run_pf(&d, &["--allow-extra-files", "--strict", "--format", "json"]);
        assert_eq!(ok_extra.status.code(), Some(0));
    }

    // Trap 7: Tampered pen_layers strokes sum mismatch.
    {
        let d = clone_dir("gcode-pen-layers", "trap-sum-mismatch");
        let mp = d.join("manifest.json");
        let mut m: Value = serde_json::from_slice(&fs::read(&mp).unwrap()).unwrap();
        let prev = m["files"][0]["strokes"].as_u64().unwrap();
        m["files"][0]["strokes"] = Value::from(prev + 5);
        fs::write(&mp, serde_json::to_vec_pretty(&m).unwrap()).unwrap();
        assert_trap("sum mismatch", &d, &["--strict"], "E_STATS_MISMATCH", false);
    }

    // Trap 8: Corrupted child G-code (G0 rapid while pen-down).
    {
        let d = clone_dir("gcode-pen-layers", "trap-drag-rapid");
        let mp = d.join("manifest.json");
        let m: Value = serde_json::from_slice(&fs::read(&mp).unwrap()).unwrap();
        let fname = m["files"][0]["pen_files"][0]["file"].as_str().unwrap();
        let fp = d.join(fname);
        let mut gcode = fs::read_to_string(&fp).unwrap();
        gcode = gcode.replace("M3 S90", "M3 S90\nG0 X20 Y20");
        fs::write(&fp, gcode).unwrap();
        assert_trap("drag rapid", &d, &["--strict"], "E_DRAG_RAPID", false);
    }

    // Trap 9: .wsproj bundle schema/privacy leak.
    {
        let d = clone_dir("wsproj", "trap-wsproj-leak");
        let wp = d.join("book.wsproj");
        let mut w: Value = serde_json::from_slice(&fs::read(&wp).unwrap()).unwrap();
        w["doc"]["pages"][0]["objects"][0]["strokes"][0]["pressure"] = serde_json::json!([1.0]);
        w["doc"]["pages"][0]["objects"][0]["serialPort"] = Value::from("/dev/ttyUSB0");
        fs::write(&wp, serde_json::to_vec(&w).unwrap()).unwrap();
        assert_trap(
            "wsproj leak",
            &d,
            &["--strict"],
            "E_WSPROJ_SCHEMA_LEAK",
            false,
        );
        assert_trap(
            "wsproj privacy",
            &d,
            &["--strict"],
            "E_WSPROJ_PRIVACY_LEAK",
            false,
        );
    }

    // Trap 10a/10b: HTML preview CSP stripped & external script URL injected.
    {
        let d1 = clone_dir("html", "trap-html-csp");
        let hp1 = d1.join("book.preview.html");
        let html1 = fs::read_to_string(&hp1)
            .unwrap()
            .replace("default-src 'none';", "");
        fs::write(&hp1, html1).unwrap();
        assert_trap("html csp", &d1, &["--strict"], "E_HTML_CSP_MISSING", false);

        let d2 = clone_dir("html", "trap-html-ext");
        let hp2 = d2.join("book.preview.html");
        let html2 = fs::read_to_string(&hp2).unwrap().replace(
            "</body>",
            "<script src=\"https://evil.example/x.js\"></script></body>",
        );
        fs::write(&hp2, html2).unwrap();
        assert_trap(
            "html ext",
            &d2,
            &["--strict"],
            "E_HTML_EXTERNAL_ASSET",
            false,
        );
    }

    // Trap 11: hp7475a profile auto-enforces 6-pen carousel (`SP7;` rejected).
    {
        let d = clone_dir("hpgl-hp7475a", "trap-hp7475a-sp7");
        let hp = d.join("page-001.hpgl");
        let txt = fs::read_to_string(&hp).unwrap().replace("SP1;", "SP7;");
        fs::write(&hp, txt).unwrap();
        assert_trap(
            "hp7475a sp7",
            &d,
            &["--strict"],
            "E_INVALID_CAROUSEL_SLOT",
            false,
        );
    }

    // Trap 12: Malformed manifest numeric type returns exit 2 cleanly (no crash).
    {
        let d = clone_dir("dxf-guides", "trap-bad-float-type");
        let mp = d.join("manifest.json");
        let mut m: Value = serde_json::from_slice(&fs::read(&mp).unwrap()).unwrap();
        m["files"][0]["pen_down_mm"] = Value::from("abc");
        fs::write(&mp, serde_json::to_vec_pretty(&m).unwrap()).unwrap();
        assert_trap(
            "bad float type",
            &d,
            &["--strict"],
            "E_MANIFEST_SCHEMA",
            false,
        );
    }

    // Trap 13a/13b: HTML comment-spoofed CSP and CSS url() external URL.
    {
        let d1 = clone_dir("html", "trap-html-comment-csp");
        let hp1 = d1.join("book.preview.html");
        let html1 = fs::read_to_string(&hp1).unwrap().replace(
            "<meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; img-src data:;\">",
            "<!-- <meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none';\"> -->",
        );
        fs::write(&hp1, html1).unwrap();
        assert_trap(
            "html comment csp",
            &d1,
            &["--strict"],
            "E_HTML_CSP_MISSING",
            false,
        );

        let d2 = clone_dir("html", "trap-html-css-url");
        let hp2 = d2.join("book.preview.html");
        let html2 = fs::read_to_string(&hp2).unwrap().replace(
            "</style>",
            "body { background: url(https://evil.example/bg.png); }\n</style>",
        );
        fs::write(&hp2, html2).unwrap();
        assert_trap(
            "html css url",
            &d2,
            &["--strict"],
            "E_HTML_EXTERNAL_ASSET",
            false,
        );
    }

    // Missing bundle dir exits 1 cleanly.
    let miss = run_pf(&tmp_dir.path().join("no-such-bundle"), &[]);
    assert_eq!(miss.status.code(), Some(1));
}

#[test]
fn pressure_plotter_json_schema_preflight_and_kinematics() {
    let schema = load_schema();
    let cancel = Cancellation::default();
    let font_dir = repo_root().join("assets/font_assets");
    let primary = fs::read(font_dir.join("李国夫手写体.ttf")).unwrap();
    let fallback = fs::read(font_dir.join("霞鹜文楷.ttf")).unwrap();
    let req = RenderRequest {
        text: "实验记录：伏安法\n解：R = U / I = 10.0 Ω\n\n⟦ 次数 | U(V) | I(A) ; ── ; 1 | 2.0 | 0.2 ; 2 | 4.0 | 0.4 ⟧"
            .into(),
        fonts: FontBook::new(&primary, &[fallback]).unwrap(),
        params: Parameters {
            width: Some(1480),
            height: Some(2100),
            font_size: 48.0,
            line_spacing: 90.0,
            left_margin: 80.0,
            top_margin: 110.0,
            right_margin: 80.0,
            bottom_margin: 90.0,
            seed: 42,
            preview: false,
            ..Parameters::default()
        },
        limits: Limits::default(),
        background: None,
        extra_backgrounds: vec![],
    };
    let book = writerstudio::generate(
        &req,
        serde_json::from_value::<Options>(json!({
            "width_mm": 148.0,
            "pen_mm": 0.35,
            "mode": "hybrid",
            "compensation": "pressure",
            "page": 1
        }))
        .unwrap(),
        &cancel,
        |_| Ok(()),
    )
    .unwrap();
    let mut raw_buf = Vec::new();
    let mut sub_buf = Vec::new();
    book.write_plotter_json(&mut raw_buf, &cancel).unwrap();
    book.write_plotter_json_with_max_segment(Some(0.8), &mut sub_buf, &cancel)
        .unwrap();
    let raw_doc: Value = serde_json::from_slice(&raw_buf).unwrap();
    let sub_doc: Value = serde_json::from_slice(&sub_buf).unwrap();
    validate(&schema, &schema, &raw_doc, "$").unwrap();
    validate(&schema, &schema, &sub_doc, "$").unwrap();
    assert_stroke_invariants(&raw_doc);
    assert_stroke_invariants(&sub_doc);
    assert_eq!(raw_doc["compensation"], "pressure");
    assert_eq!(raw_doc["pages"][0]["stats"]["extra_strokes"], 0);

    let mut saw_center_widths = false;
    let mut saw_native = false;
    for blk in raw_doc["pages"][0]["blocks"].as_array().unwrap() {
        for st in blk["strokes"].as_array().unwrap() {
            if st["kind"] == "centerline" && st.get("widths_mm").is_some() {
                saw_center_widths = true;
            } else if st["kind"] == "native" {
                saw_native = true;
                assert!(st.get("widths_mm").is_none());
            }
        }
    }
    assert!(saw_center_widths && saw_native);

    let tmp = tempfile::tempdir().unwrap();
    let raw_path = tmp.path().join("pressure.plotter.json");
    let sub_path = tmp.path().join("pressure-sub.plotter.json");
    let ws_path = tmp.path().join("pressure.wsproj");
    fs::write(&raw_path, &raw_buf).unwrap();
    fs::write(&sub_path, &sub_buf).unwrap();
    let mut ws_buf = Vec::new();
    book.write(&mut ws_buf, &cancel).unwrap();
    fs::write(&ws_path, &ws_buf).unwrap();

    let py = find_python();
    let pf_script = repo_root().join("examples/plotter/plotter_json_preflight.py");
    for path in [&raw_path, &sub_path, &ws_path] {
        let out = Command::new(&py)
            .env("PYTHONUTF8", "1")
            .env("PYTHONIOENCODING", "utf-8")
            .arg(&pf_script)
            .args([path.to_str().unwrap(), "--strict"])
            .output()
            .expect("run plotter_json_preflight");
        assert!(
            out.status.success(),
            "preflight failed on {}: {}",
            path.display(),
            String::from_utf8_lossy(&out.stderr)
        );
    }

    // Reject widths_mm on native stroke in preflight.
    let mut bad_native = raw_doc.clone();
    let mut injected = false;
    for blk in bad_native["pages"][0]["blocks"].as_array_mut().unwrap() {
        for st in blk["strokes"].as_array_mut().unwrap() {
            if st["kind"] == "native" {
                let n = st["pts"].as_array().unwrap().len();
                st["widths_mm"] = json!(vec![0.35; n]);
                injected = true;
                break;
            }
        }
        if injected {
            break;
        }
    }
    assert!(injected);
    let bad_path = tmp.path().join("bad-native-widths.plotter.json");
    fs::write(&bad_path, serde_json::to_vec(&bad_native).unwrap()).unwrap();
    let bad_out = Command::new(&py)
        .env("PYTHONUTF8", "1")
        .env("PYTHONIOENCODING", "utf-8")
        .arg(&pf_script)
        .args([bad_path.to_str().unwrap(), "--strict"])
        .output()
        .expect("run preflight on bad native widths_mm");
    assert_eq!(bad_out.status.code(), Some(2));

    let kin_script = repo_root().join("examples/plotter/plotter_json_to_kinematics.py");
    let sum_out = Command::new(&py)
        .env("PYTHONUTF8", "1")
        .env("PYTHONIOENCODING", "utf-8")
        .arg(&kin_script)
        .args([
            sub_path.to_str().unwrap(),
            "--kinematics",
            "corexy",
            "--output-format",
            "summary",
        ])
        .output()
        .expect("run kinematics summary");
    assert!(
        sum_out.status.success(),
        "{}",
        String::from_utf8_lossy(&sum_out.stderr)
    );
    let summary: Value = serde_json::from_slice(&sum_out.stdout).unwrap();
    assert!(summary["width_mm_range"].as_array().unwrap().len() == 2);

    let jsonl_out = Command::new(&py)
        .env("PYTHONUTF8", "1")
        .env("PYTHONIOENCODING", "utf-8")
        .arg(&kin_script)
        .args([
            sub_path.to_str().unwrap(),
            "--kinematics",
            "corexy",
            "--output-format",
            "jsonl",
        ])
        .output()
        .expect("run kinematics jsonl");
    assert!(
        jsonl_out.status.success(),
        "{}",
        String::from_utf8_lossy(&jsonl_out.stderr)
    );
    let mut saw_row_w = false;
    let mut saw_native_no_w = false;
    for line in String::from_utf8(jsonl_out.stdout).unwrap().lines() {
        let row: Value = serde_json::from_str(line).unwrap();
        if row["kind"] == "centerline" && row.get("width_mm").is_some() {
            saw_row_w = true;
        } else if row["kind"] == "native" {
            saw_native_no_w = true;
            assert!(row.get("width_mm").is_none());
        }
    }
    assert!(saw_row_w && saw_native_no_w);

    let csv_out = Command::new(&py)
        .env("PYTHONUTF8", "1")
        .env("PYTHONIOENCODING", "utf-8")
        .arg(&kin_script)
        .args([
            sub_path.to_str().unwrap(),
            "--kinematics",
            "corexy",
            "--output-format",
            "csv",
        ])
        .output()
        .expect("run kinematics csv");
    assert!(
        csv_out.status.success(),
        "{}",
        String::from_utf8_lossy(&csv_out.stderr)
    );
    let csv_text = String::from_utf8(csv_out.stdout).unwrap();
    let header = csv_text.lines().next().unwrap();
    assert!(
        !header.contains("width_mm"),
        "CSV header must remain stable"
    );
}
