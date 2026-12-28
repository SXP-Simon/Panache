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
    path::{Path, PathBuf},
    process::Command,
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
            && num < min - 1e-12
        {
            return Err(format!("{path}: {num} < minimum {min}"));
        }
        if let Some(max) = schema.get("maximum").and_then(Value::as_f64)
            && num > max + 1e-12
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

    // 3. Schema rejects unknown root property and invalid origin.
    let mut bad_extra = raw_doc.clone();
    bad_extra["extra_field"] = json!(1);
    assert!(validate(&schema, &schema, &bad_extra, "$").is_err());
    let mut bad_origin = raw_doc.clone();
    bad_origin["origin"] = json!("bottom_left");
    assert!(validate(&schema, &schema, &bad_origin, "$").is_err());

    // 4. Exercise Python kinematics kit offline on real exported JSON.
    let tmp = std::env::temp_dir().join(format!("panache-kin-test-{}", std::process::id()));
    fs::create_dir_all(&tmp).unwrap();
    let raw_path = tmp.join("raw.plotter.json");
    let sub_path = tmp.join("sub.plotter.json");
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

    let corexy_csv = run_py(&[
        raw_path.to_str().unwrap(),
        "--kinematics",
        "corexy",
        "--output-format",
        "csv",
    ]);
    assert!(corexy_csv.status.success());
    assert!(
        String::from_utf8(corexy_csv.stdout)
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
    assert!(scara_raw.status.success(), "{scara_raw:?}");
    assert!(scara_sub.status.success(), "{scara_sub:?}");
    let raw_sum: Value = serde_json::from_slice(&scara_raw.stdout).unwrap();
    let sub_sum: Value = serde_json::from_slice(&scara_sub.stdout).unwrap();
    assert!(raw_sum["max_fk_error_mm"].as_f64().unwrap() < 1e-9);
    assert!(sub_sum["max_fk_error_mm"].as_f64().unwrap() < 1e-9);
    assert!(
        sub_sum["max_chord_error_mm"].as_f64().unwrap()
            < raw_sum["max_chord_error_mm"].as_f64().unwrap(),
        "subdivision must reduce SCARA chord error: sub={sub_sum} vs raw={raw_sum}"
    );

    let oob = run_py(&[
        raw_path.to_str().unwrap(),
        "--kinematics",
        "scara",
        "--offset-mm",
        "500,500",
    ]);
    assert_eq!(oob.status.code(), Some(2), "out-of-reach must exit with 2");

    let _ = fs::remove_dir_all(&tmp);
}
