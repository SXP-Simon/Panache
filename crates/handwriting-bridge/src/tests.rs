#[path = "../../handwriting-core/tests/support/images.rs"]
mod image_support;
use crate::{
    api::{Request, Upload, execute},
    handwriting_bridge_call, handwriting_bridge_free,
};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    ffi::{CStr, CString},
    path::PathBuf,
    thread,
    time::Duration,
};

fn imports_complex_word_through_the_mobile_document_command() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("复杂文档.docx");
    let bytes = include_bytes!("../../handwriting-core/tests/fixtures/documents/complex-word.docx");
    std::fs::write(&path, bytes).unwrap();
    let response = execute(Request {
        command: "import".into(),
        data_dir: root.path().into(),
        font_dir: PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/font_assets"),
        fields: HashMap::new(),
        files: HashMap::from([(
            "file".into(),
            Upload {
                name: "复杂文档.docx".into(),
                path,
            },
        )]),
        task_id: String::new(),
    })
    .unwrap();
    let text = response["text"].as_str().unwrap();
    assert!(text.contains("(a+b)/(c)"), "{text}");
    assert!(text.contains("嵌套左"), "{text}");
    assert!(text.find("表格之前").unwrap() < text.find("合并表头").unwrap());
    assert!(text.find("合并表头").unwrap() < text.find("表格之后").unwrap());
    assert!(!text.contains("已删除内容"));

    let import = |name: &str, bytes: &[u8]| {
        let path = root.path().join(name);
        std::fs::write(&path, bytes).unwrap();
        execute(Request {
            command: "import".into(),
            data_dir: root.path().into(),
            font_dir: PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/font_assets"),
            fields: HashMap::new(),
            files: HashMap::from([(
                "file".into(),
                Upload {
                    name: name.into(),
                    path,
                },
            )]),
            task_id: String::new(),
        })
        .unwrap()
    };
    let response = import(
        "stem-homework.docx",
        include_bytes!("../../handwriting-core/tests/fixtures/documents/stem/stem-homework.docx"),
    );
    assert_eq!(response["warnings"], json!([]));
    let text = response["text"].as_str().unwrap();
    assert!(text.contains("数学与物理作业"));
    let images: Vec<_> = handwriting_core::text::parse(text)
        .into_iter()
        .filter_map(|node| match node {
            handwriting_core::text::Node::Image { data, .. } => Some(data),
            _ => None,
        })
        .collect();
    assert_eq!(images.len(), 1);
    use base64::Engine;
    let image_bytes = base64::engine::general_purpose::STANDARD
        .decode(images[0].split_once(',').unwrap().1)
        .unwrap();
    let image =
        handwriting_core::imaging::decode(&image_bytes, &handwriting_core::Limits::default())
            .unwrap();
    assert_eq!((image.width(), image.height()), (660, 210));

    let response = import(
        "unsupported-word-image.docx",
        include_bytes!(
            "../../handwriting-core/tests/fixtures/documents/stem/unsupported-word-image.docx"
        ),
    );
    assert_eq!(response["text"], "kept body");
    assert_eq!(response["warnings"], json!(["unsupported_word_image"]));
}

#[test]
fn local_engine_lifecycle_and_abi() {
    let root = tempfile::tempdir().unwrap();
    let font_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/font_assets");
    let call = |command: &str,
                fields: HashMap<String, String>,
                files: HashMap<String, Upload>,
                id: &str| {
        execute(Request {
            command: command.into(),
            data_dir: root.path().into(),
            font_dir: font_dir.clone(),
            fields,
            files,
            task_id: id.into(),
        })
    };
    let simple = |cmd: &str, id: &str| call(cmd, HashMap::new(), HashMap::new(), id);
    simple("reset", "").unwrap();
    imports_complex_word_through_the_mobile_document_command();
    assert_eq!(simple("fonts", "").unwrap()[0], "神韵英子楷书.ttf");
    assert_eq!(
        simple("status", "missing").unwrap_err().code,
        "task_not_found"
    );
    let outside = tempfile::NamedTempFile::new().unwrap();
    let files = HashMap::from([(
        "file".into(),
        Upload {
            name: "text.txt".into(),
            path: outside.path().into(),
        },
    )]);
    assert_eq!(
        call("import", HashMap::new(), files, "").unwrap_err().code,
        "invalid_upload"
    );
    // 2026-10-24：移动 ABI 必须返回与 HTTP 同源的完整校正图片和排版坐标。
    let paper = image::RgbaImage::from_fn(400, 500, |x, y| {
        let line = (50..420)
            .step_by(60)
            .any(|row| y >= row + x / 20 && y < row + x / 20 + 4);
        let shade = if line && (30..370).contains(&x) {
            220
        } else {
            245
        };
        image::Rgba([shade, shade, shade, 255])
    });
    let pdf_path = root.path().join("paper.pdf");
    let mut pdf = handwriting_core::export::PdfExport::new();
    pdf.add(&paper).unwrap();
    std::fs::write(&pdf_path, pdf.finish()).unwrap();
    let imported = call(
        "pdf_page",
        HashMap::from([("mode".into(), "fill".into())]),
        HashMap::from([(
            "file".into(),
            Upload {
                name: "paper.pdf".into(),
                path: pdf_path,
            },
        )]),
        "",
    )
    .unwrap();
    assert_eq!(imported["pageCount"], 1);
    assert!(
        imported["backgroundPng"]
            .as_str()
            .unwrap()
            .starts_with("iVBOR")
    );
    let paper_path = root.path().join("paper.png");
    paper.save(&paper_path).unwrap();
    let expected =
        handwriting_core::imaging::identify(&image::DynamicImage::ImageRgba8(paper)).unwrap();
    let identified = call(
        "identify",
        HashMap::new(),
        HashMap::from([(
            "file".into(),
            Upload {
                name: "paper.png".into(),
                path: paper_path,
            },
        )]),
        "",
    )
    .unwrap();
    assert_eq!(identified, serde_json::to_value(&expected).unwrap());
    assert!(identified["correctedBackground"].as_str().unwrap().len() > 100);
    assert_eq!(identified["lineSpacing"], 60);
    let wait = |id: &str| -> Value {
        for _ in 0..600 {
            let state = simple("status", id).unwrap();
            if state["task_status"] != "processing" {
                return state;
            }
            thread::sleep(Duration::from_millis(10));
        }
        panic!("worker timed out")
    };
    for mode in [
        "preview",
        "layered",
        "math",
        "image",
        "text_limit",
        "pdf",
        "zip",
        "writerstudio",
        "writerstudio_gcode",
        "writerstudio_invalid",
        "writerstudio_cancel",
        "cancel",
        "invalid",
    ] {
        let fields = fields_for(mode);
        // 2026-10-15：公式经移动端同一 C ABI 进入真实 worker，不只测试直接 Rust 函数。
        let submitted = if matches!(
            mode,
            "math" | "image" | "writerstudio" | "writerstudio_gcode"
        ) {
            let input = CString::new(
                json!({
                    "command":"submit", "data_dir":root.path(), "font_dir":font_dir,
                    "fields":fields
                })
                .to_string(),
            )
            .unwrap();
            let response = bridge_response(Some(&input));
            assert_eq!(response["ok"], true, "{response}");
            response["data"].clone()
        } else {
            call("submit", fields, HashMap::new(), "").unwrap()
        };
        let id = submitted["task_id"].as_str().unwrap();
        if matches!(mode, "cancel" | "writerstudio_cancel") {
            simple("cancel", id).unwrap();
        }
        let state = wait(id);
        match mode {
            "writerstudio" => {
                let result = simple("result", id).unwrap();
                assert_eq!(state["task_status"], "completed", "{state}");
                assert_eq!(state["pages_completed"], 2);
                assert_eq!(result["content_type"], "application/octet-stream");
                assert!(result["pages"].as_array().unwrap().is_empty());
                let path = PathBuf::from(result["result"].as_str().unwrap());
                assert!(path.ends_with("panache.wsproj"));
                let bytes = std::fs::read(&path).unwrap();
                let project: Value = serde_json::from_slice(&bytes).unwrap();
                assert_eq!(project["format"], "writerstudio-project");
                assert_eq!(project["doc"]["pages"].as_array().unwrap().len(), 2);
                let stats = &project["metadata"]["panache"]["pages"][0];
                assert!(stats["native_strokes"].as_u64().unwrap() > 0);
                assert!(project.get("machine").is_none());
                assert!(!path.with_file_name("export.partial").exists());
            }
            "writerstudio_gcode" => {
                let result = simple("result", id).unwrap();
                assert_eq!(state["task_status"], "completed", "{state}");
                assert_eq!(result["content_type"], "text/plain; charset=utf-8");
                let path = PathBuf::from(result["result"].as_str().unwrap());
                assert!(path.ends_with("panache.gcode"));
                let gcode = std::fs::read_to_string(&path).unwrap();
                assert!(gcode.contains("G21") && gcode.contains("G0 Z3") && gcode.contains("M2"));
            }
            "writerstudio_invalid" => {
                assert_eq!(state["task_status"], "failed", "{state}");
                assert!(simple("result", id).is_err());
                assert!(!root.path().join("tasks").join(id).exists());
            }
            "cancel" | "writerstudio_cancel" => {
                assert_eq!(state["task_status"], "cancelled");
                assert!(!root.path().join("tasks").join(id).exists());
                assert_eq!(state["error_code"], "cancelled");
                assert!(simple("result", id).is_err());
            }
            "text_limit" => {
                assert_eq!(state["task_status"], "failed");
                assert!(
                    state["error_message"]
                        .as_str()
                        .unwrap()
                        .contains("文本过长")
                );
            }
            "invalid" => {
                assert_eq!(state["task_status"], "failed");
                assert!(
                    state["error_code"]
                        .as_str()
                        .is_some_and(|code| !code.is_empty())
                );
            }
            "preview" | "math" | "image" | "layered" => assert_preview(&state, mode == "layered"),
            _ => {
                assert_eq!(state["task_status"], "completed", "{state}");
                let bytes = std::fs::read(state["result"].as_str().unwrap()).unwrap();
                assert!(bytes.starts_with(if mode == "pdf" { b"%PDF-" } else { b"PK" }));
            }
        }
    }
    simple("reset", "").unwrap();
    assert!(!root.path().join("tasks").exists());
    check_svg_fonts_and_textless_calibration();
}

#[test]
fn abi_returns_json_for_valid_malformed_and_null_requests() {
    let root = tempfile::tempdir().unwrap();
    let version = CString::new(
        json!({
            "command":"version", "data_dir":root.path(), "font_dir":root.path()
        })
        .to_string(),
    )
    .unwrap();
    let reply = bridge_response(Some(&version));
    assert_eq!(reply["ok"], true);
    assert_eq!(reply["data"]["capabilities"]["writerstudio"], true);
    assert_eq!(
        bridge_response(Some(c"not-json"))["code"],
        "invalid_request"
    );
    assert_eq!(bridge_response(None)["code"], "invalid_request");
    unsafe { handwriting_bridge_free(std::ptr::null_mut()) };
}

fn bridge_response(input: Option<&CStr>) -> Value {
    unsafe {
        let output = handwriting_bridge_call(input.map_or(std::ptr::null(), CStr::as_ptr));
        let response = serde_json::from_slice(CStr::from_ptr(output).to_bytes());
        handwriting_bridge_free(output);
        response.unwrap()
    }
}

fn fields_for(mode: &str) -> HashMap<String, String> {
    let mut fields: HashMap<String, String> = [
        (
            "text",
            "第一页 √((a)/(b)) + xₙ²\n---\n第二页 ((a)/(b))/((c)/(d)) + (AB)⃗",
        ),
        ("width", "420"),
        ("height", "320"),
        ("font_size", "32"),
        ("line_spacing", "45"),
        ("left_margin", "20"),
        ("right_margin", "20"),
        ("top_margin", "20"),
        ("bottom_margin", "20"),
        ("seed", "42"),
    ]
    .into_iter()
    .map(|(k, v)| (k.into(), v.into()))
    .collect();
    match mode {
        "pdf" | "zip" => {
            fields.insert("preview".into(), "false".into());
            fields.insert("pdf_save".into(), (mode == "pdf").to_string());
        }
        "writerstudio" | "writerstudio_gcode" | "writerstudio_invalid" | "writerstudio_cancel" => {
            fields.insert("preview".into(), "false".into());
            fields.insert(
                "text".into(),
                "⟦ 甲 | 乙 ; ── ; 1 | 2 ⟧\n---\n第二页 √((a)/(b))".into(),
            );
            fields.insert("height".into(), "315".into());
            fields.insert("font_size".into(), "24".into());
            fields.insert("line_spacing".into(), "36".into());
            fields.insert("hand_drawn_tables".into(), "true".into());
            fields.insert(
                "writerstudio".into(),
                json!({
                    "width_mm": 148, "pen_mm":0.35, "mode":"hybrid", "compensation":"light"
                })
                .to_string(),
            );
            if mode == "writerstudio_gcode" {
                fields.insert(
                    "writerstudio".into(),
                    json!({
                        "width_mm": 148, "pen_mm":0.35, "mode":"hybrid", "compensation":"light", "page": 1
                    })
                    .to_string(),
                );
                fields.insert("plotter_format".into(), "gcode".into());
            } else if mode == "writerstudio_invalid" {
                fields.insert("writerstudio".into(), r#"{"page":0,"width_mm":148}"#.into());
            } else if mode == "writerstudio_cancel" {
                fields.insert("text".into(), "取消\n".repeat(1000));
            }
        }
        "cancel" => {
            fields.insert("text".into(), "取消\n".repeat(1000));
        }
        "invalid" => {
            fields.insert("width".into(), "1000000".into());
        }
        "image" => {
            fields.insert("text".into(), image_support::image_document());
        }
        "math" => {
            fields.insert(
                "text".into(),
                "√((a)/(b)) + xₙ²\n---\n((a)/(b))/((c)/(d)) + (AB)⃗".into(),
            );
        }
        "layered" => {
            fields.insert("ink_layers".into(), "true".into());
        }
        "text_limit" => {
            fields.insert("text".into(), "字".repeat(20_001));
        }
        "preview" => (),
        _ => panic!("unexpected scenario {mode}"),
    }
    fields
}

fn assert_preview(state: &Value, layered: bool) {
    assert_eq!(state["task_status"], "completed", "{state}");
    assert_eq!(state["task_stage"], "completed");
    assert_eq!(state["pages_completed"], 2);
    assert!(state["error_code"].is_null());
    assert_eq!(state["pages"].as_array().unwrap().len(), 2);
    let bytes = std::fs::read(state["pages"][0].as_str().unwrap()).unwrap();
    if layered {
        use base64::{Engine, engine::general_purpose::STANDARD};

        let page: Value = serde_json::from_slice(&bytes).unwrap();
        for layer in ["paper", "ink"] {
            let png = STANDARD.decode(page[layer].as_str().unwrap()).unwrap();
            assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));
        }
    } else {
        assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
    }
}

fn check_svg_fonts_and_textless_calibration() {
    let root = tempfile::tempdir().unwrap();
    let font_dir = root.path().join("fonts");
    std::fs::create_dir_all(&font_dir).unwrap();
    let bundled = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/font_assets");
    std::fs::copy(bundled.join("霞鹜文楷.ttf"), font_dir.join("霞鹜文楷.ttf")).unwrap();
    let svg_font = br#"<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg">
  <defs>
    <font id="BridgeEMS" horiz-adv-x="500">
      <font-face font-family="BridgeEMS" units-per-em="1000" ascent="800" descent="-200"/>
      <glyph unicode="A" horiz-adv-x="600" d="M 50 0 L 300 700 L 550 0 M 150 280 L 450 280"/>
      <glyph unicode=" " horiz-adv-x="300"/>
    </font>
  </defs>
</svg>"#;
    std::fs::write(font_dir.join("aaa-bridge.svg"), svg_font).unwrap();
    std::fs::write(
        font_dir.join("plain-diagram.svg"),
        b"<svg xmlns=\"http://www.w3.org/2000/svg\"><rect width=\"8\" height=\"8\"/></svg>",
    )
    .unwrap();
    let call = |command: &str, fields: HashMap<String, String>, id: &str| {
        execute(Request {
            command: command.into(),
            data_dir: root.path().into(),
            font_dir: font_dir.clone(),
            fields,
            files: HashMap::new(),
            task_id: id.into(),
        })
    };
    let listed = call("fonts", HashMap::new(), "").unwrap();
    let names: Vec<String> = serde_json::from_value(listed).unwrap();
    assert!(names.contains(&"aaa-bridge.svg".into()), "{names:?}");
    assert!(!names.contains(&"plain-diagram.svg".into()), "{names:?}");
    assert_eq!(names[0], "霞鹜文楷.ttf", "{names:?}");

    let poll = |id: &str| -> Value {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
        loop {
            let state = call("status", HashMap::new(), id).unwrap();
            match state["task_status"].as_str() {
                Some("completed") => return state,
                Some("pending" | "processing") if std::time::Instant::now() < deadline => {
                    std::thread::sleep(std::time::Duration::from_millis(25));
                }
                _ => panic!("unexpected task state: {state}"),
            }
        }
    };

    let mut fields = HashMap::from([
        ("preview".into(), "false".into()),
        ("pdf_save".into(), "false".into()),
        ("font_option".into(), "aaa-bridge.svg".into()),
        ("text".into(), "A A".into()),
        ("font_size".into(), "24".into()),
        ("line_spacing".into(), "36".into()),
        ("width".into(), "420".into()),
        ("height".into(), "240".into()),
        ("left_margin".into(), "10".into()),
        ("right_margin".into(), "10".into()),
        ("top_margin".into(), "10".into()),
        ("bottom_margin".into(), "10".into()),
        ("seed".into(), "0".into()),
        (
            "writerstudio".into(),
            r#"{"width_mm":148,"pen_mm":0.35,"mode":"hybrid","page":1}"#.into(),
        ),
        ("plotter_format".into(), "json".into()),
    ]);
    let svg_res = call("submit", fields.clone(), "").unwrap();
    let svg_id = svg_res["task_id"].as_str().unwrap();
    let _ = poll(svg_id);
    let result = call("result", HashMap::new(), svg_id).unwrap();
    let json_bytes = std::fs::read(result["result"].as_str().unwrap()).unwrap();
    let payload: Value = serde_json::from_slice(&json_bytes).unwrap();
    let page = &payload["pages"][0]["stats"];
    assert!(page["native_strokes"].as_u64().unwrap() > 0, "{page}");
    assert_eq!(page["centerline_strokes"].as_u64(), Some(0), "{page}");

    fields.remove("text");
    fields.remove("font_option");
    fields.insert("height".into(), "594".into());
    fields.insert("plotter_calibration".into(), "true".into());
    fields.insert("plotter_format".into(), "gcode".into());
    let cal_res = call("submit", fields, "").unwrap();
    let cal_id = cal_res["task_id"].as_str().unwrap();
    let _ = poll(cal_id);
    let cal_result = call("result", HashMap::new(), cal_id).unwrap();
    let gcode = std::fs::read_to_string(cal_result["result"].as_str().unwrap()).unwrap();
    assert!(gcode.contains("G21"), "{gcode}");
    assert!(gcode.contains("G90"), "{gcode}");
    assert!(gcode.contains("G1 "), "{gcode}");
    call("reset", HashMap::new(), "").unwrap();
}
