use super::*;
use handwriting_core::export;

#[tokio::test]
async fn photo_payload_is_accepted_but_body_limit_is_preserved() {
    let (_dir, s) = setup();
    let document = image_support::image_document();
    let id = generate(&s, &[("text", &document)]).await;
    let (status, bytes) = call(&s, &format!("/api/generate_handwriting/task/{id}/result")).await;
    assert_eq!(status, StatusCode::OK);
    assert!(!bytes.is_empty());
    let (status, error) = send(
        &s,
        "/api/generate_handwriting",
        &[("text", &"字".repeat(100_001))],
        None,
    )
    .await;
    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(error["error_code"], "text_limit");
}

#[tokio::test]
async fn real_generation_preview_pdf_zip_and_idempotent_download() {
    let (_dir, s) = setup();
    for (extra, content_type, attachment) in [
        (
            vec![("preview", "true"), ("full_preview", "false")],
            "image/png",
            None,
        ),
        (
            vec![("preview", "true"), ("full_preview", "true")],
            "application/json",
            None,
        ),
        (
            vec![
                ("preview", "true"),
                ("full_preview", "false"),
                ("ink_layers", "true"),
            ],
            "application/json",
            None,
        ),
        (
            vec![("pdf_save", "true")],
            "application/pdf",
            Some("attachment; filename=images.pdf"),
        ),
        (
            vec![("preview", "false")],
            "application/zip",
            Some("attachment; filename=images.zip"),
        ),
    ] {
        let id = generate(&s, &extra).await;
        let (_, state) = call(&s, &format!("/api/generate_handwriting/task/{id}")).await;
        let state: serde_json::Value = serde_json::from_slice(&state).unwrap();
        assert_eq!(state["task_stage"], "completed");
        assert_eq!(
            state["pages_completed"],
            if extra.contains(&("full_preview", "false")) {
                1
            } else {
                2
            }
        );
        let path = format!("/api/generate_handwriting/task/{id}/result");
        let response = s
            .router()
            .oneshot(Request::builder().uri(&path).body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.headers()["content-type"], content_type);
        assert_eq!(
            header(response.headers(), "content-disposition"),
            attachment
        );
        let bytes = axum::body::to_bytes(response.into_body(), 32 * 1024 * 1024)
            .await
            .unwrap();
        assert_eq!(bytes.as_ref(), call(&s, &path).await.1.as_slice());
        if extra.contains(&("pdf_save", "true")) {
            assert!(bytes.starts_with(b"%PDF-"));
        } else if extra.contains(&("preview", "false")) {
            assert!(bytes.starts_with(b"PK"));
        } else if extra.contains(&("ink_layers", "true")) {
            let data: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
            let layers = data["layers"].as_array().unwrap();
            assert_eq!(layers.len(), 1);
            for kind in ["paper", "ink"] {
                assert!(layers[0][kind].as_str().unwrap().starts_with("iVBORw0KGgo"));
            }
        } else if extra.contains(&("full_preview", "false")) {
            assert!(bytes.starts_with(b"\x89PNG"));
        } else {
            let data: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
            assert_eq!(data["images"].as_array().unwrap().len(), 2);
        }
    }
}

#[tokio::test]
async fn writerstudio_negotiates_validates_and_publishes_a_repeatable_attachment() {
    let (dir, s) = setup();
    let (_, info) = call(&s, "/api/version").await;
    let info: serde_json::Value = serde_json::from_slice(&info).unwrap();
    assert_eq!(info["capabilities"]["writerstudio"], true);
    let (status, _) = send(
        &s,
        "/api/generate_handwriting",
        &[
            ("text", "test"),
            ("preview", "false"),
            ("writerstudio", r#"{"width_mm":148,"page":0}"#),
        ],
        None,
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(s.0.store.lock().unwrap().tasks.is_empty());

    for selected in [None, Some(2_u32)] {
        let mut options = serde_json::json!({
            "width_mm": 148, "pen_mm": 0.35, "mode": "hybrid", "compensation": "light"
        });
        if let Some(number) = selected {
            options["page"] = number.into();
        }
        let id = generate(
            &s,
            &[
                ("preview", "false"),
                ("pdf_save", "false"),
                ("text", "⟦ 甲 | 乙 ; ── ; 1 | 2 ⟧\n---\n第二页 √((a)/(b))"),
                ("width", "420"),
                ("height", "315"),
                ("seed", "0"),
                ("hand_drawn_tables", "true"),
                ("ink_layers", "true"),
                ("writerstudio", &options.to_string()),
            ],
        )
        .await;
        let path = format!("/api/generate_handwriting/task/{id}/result");
        let response = s
            .router()
            .oneshot(Request::builder().uri(&path).body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.headers()["content-type"],
            "application/octet-stream"
        );
        assert_eq!(
            header(response.headers(), "content-disposition"),
            Some("attachment; filename=panache.wsproj")
        );
        let bytes = axum::body::to_bytes(response.into_body(), 24 * 1024 * 1024)
            .await
            .unwrap();
        assert_eq!(bytes.as_ref(), call(&s, &path).await.1.as_slice());
        let project: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(project["format"], "writerstudio-project");
        assert!(project.get("machine").is_none());
        let stats = &project["metadata"]["panache"]["pages"][0];
        assert_eq!(stats["page"], selected.unwrap_or(1));
        if selected.is_none() {
            assert!(stats["native_strokes"].as_u64().unwrap() > 0);
        }
        let doc = &project["doc"];
        let pages = doc["pages"]
            .as_array()
            .map_or(std::slice::from_ref(doc), Vec::as_slice);
        assert_eq!(pages.len(), if selected.is_some() { 1 } else { 2 });
        for page in pages {
            assert_eq!(page["page"]["width"].as_f64(), Some(148.));
            assert_eq!(page["page"]["height"].as_f64(), Some(111.));
            assert!(!page["objects"][0]["strokes"].as_array().unwrap().is_empty());
        }
        let results = dir.path().join("results");
        assert!(results.join(format!("{id}.wsproj")).is_file());
        assert!(!results.join(format!("{id}.partial")).exists());
        assert!(!results.join(format!("{id}.zip")).exists());
    }
}

#[tokio::test]
async fn plotter_formats_deliver_open_json_svg_and_offline_gcode() {
    let (_dir, s) = setup();
    let (status, _) = send(
        &s,
        "/api/generate_handwriting",
        &[
            ("text", "test"),
            ("preview", "false"),
            ("writerstudio", r#"{"width_mm":148}"#),
            ("plotter_format", "gcode"),
        ],
        None,
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let base_text = "⟦ 甲 | 乙 ; ── ; 1 | 2 ⟧\n---\n第二页 √((a)/(b))";
    let json_id = generate(
        &s,
        &[
            ("preview", "false"),
            ("pdf_save", "false"),
            ("text", base_text),
            ("width", "420"),
            ("height", "315"),
            ("seed", "0"),
            ("hand_drawn_tables", "true"),
            (
                "writerstudio",
                r#"{"width_mm":148,"pen_mm":0.35,"mode":"hybrid"}"#,
            ),
            ("plotter_format", "json"),
        ],
    )
    .await;
    let resp = s
        .router()
        .oneshot(
            Request::builder()
                .uri(format!("/api/generate_handwriting/task/{json_id}/result"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(resp.headers()["content-type"], "application/json");
    assert_eq!(
        header(resp.headers(), "content-disposition"),
        Some("attachment; filename=panache.plotter.json")
    );
    let body = axum::body::to_bytes(resp.into_body(), 24 * 1024 * 1024)
        .await
        .unwrap();
    let payload: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(payload["format"], "panache-plotter");
    assert_eq!(payload["origin"], "top_left");
    assert_eq!(payload["pages"].as_array().unwrap().len(), 2);
    let stroke = &payload["pages"][0]["blocks"][0]["strokes"][0];
    assert_eq!(
        stroke["pressure"].as_array().unwrap().len(),
        stroke["pts"].as_array().unwrap().len()
    );
    assert!(!payload["pages"][0]["pens"].as_array().unwrap().is_empty());

    let sub_id = generate(
        &s,
        &[
            ("preview", "false"),
            ("pdf_save", "false"),
            ("text", base_text),
            ("width", "420"),
            ("height", "315"),
            ("seed", "0"),
            ("hand_drawn_tables", "true"),
            ("writerstudio", r#"{"width_mm":148,"page":1}"#),
            ("plotter_format", "json"),
            ("plotter_max_segment_mm", "0.8"),
        ],
    )
    .await;
    let (_, sub_body) = call(
        &s,
        &format!("/api/generate_handwriting/task/{sub_id}/result"),
    )
    .await;
    let sub_doc: serde_json::Value = serde_json::from_slice(&sub_body).unwrap();
    for blk in sub_doc["pages"][0]["blocks"].as_array().unwrap() {
        for st in blk["strokes"].as_array().unwrap() {
            for w in st["pts"].as_array().unwrap().windows(2) {
                let d = (w[1][0].as_f64().unwrap() - w[0][0].as_f64().unwrap())
                    .hypot(w[1][1].as_f64().unwrap() - w[0][1].as_f64().unwrap());
                assert!(d <= 0.802, "segment exceeded 0.8mm: {d}");
            }
        }
    }

    let svg_id = generate(
        &s,
        &[
            ("preview", "false"),
            ("pdf_save", "false"),
            ("text", base_text),
            ("width", "420"),
            ("height", "315"),
            ("seed", "0"),
            ("writerstudio", r#"{"width_mm":148,"page":2}"#),
            ("plotter_format", "svg"),
            ("plotter_svg_grouping", "by_color"),
        ],
    )
    .await;
    let resp = s
        .router()
        .oneshot(
            Request::builder()
                .uri(format!("/api/generate_handwriting/task/{svg_id}/result"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(resp.headers()["content-type"], "image/svg+xml");
    assert_eq!(
        header(resp.headers(), "content-disposition"),
        Some("attachment; filename=panache.svg")
    );
    let svg_body = axum::body::to_bytes(resp.into_body(), 24 * 1024 * 1024)
        .await
        .unwrap();
    assert!(
        std::str::from_utf8(&svg_body)
            .unwrap()
            .contains(r#"inkscape:groupmode="layer""#)
    );

    let axi_id = generate(
        &s,
        &[
            ("preview", "false"),
            ("pdf_save", "false"),
            ("text", base_text),
            ("width", "420"),
            ("height", "315"),
            ("seed", "0"),
            ("writerstudio", r#"{"width_mm":148,"page":2}"#),
            ("plotter_format", "svg"),
            ("plotter_svg_grouping", "axidraw"),
        ],
    )
    .await;
    let axi_resp = s
        .router()
        .oneshot(
            Request::builder()
                .uri(format!("/api/generate_handwriting/task/{axi_id}/result"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(axi_resp.status(), StatusCode::OK);
    let axi_body = axum::body::to_bytes(axi_resp.into_body(), 24 * 1024 * 1024)
        .await
        .unwrap();
    let axi_text = std::str::from_utf8(&axi_body).unwrap();
    assert!(axi_text.contains(r#"inkscape:label="%0-guide""#));
    assert!(axi_text.contains(r#"id="panache-registration-marks""#));

    let prev_id = generate(
        &s,
        &[
            ("preview", "false"),
            ("pdf_save", "false"),
            ("text", base_text),
            ("width", "420"),
            ("height", "315"),
            ("seed", "0"),
            ("writerstudio", r#"{"width_mm":148,"page":2}"#),
            ("plotter_format", "svg"),
            ("plotter_svg_grouping", "preview"),
        ],
    )
    .await;
    let prev_resp = s
        .router()
        .oneshot(
            Request::builder()
                .uri(format!("/api/generate_handwriting/task/{prev_id}/result"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(prev_resp.status(), StatusCode::OK);
    let prev_body = axum::body::to_bytes(prev_resp.into_body(), 24 * 1024 * 1024)
        .await
        .unwrap();
    let prev_text = std::str::from_utf8(&prev_body).unwrap();
    assert!(prev_text.contains(r#"inkscape:label="%0-travel""#));
    assert!(prev_text.contains(r#"inkscape:label="%0-direction""#));
    assert!(prev_text.contains(r#"id="panache-start-dots""#));

    for (extra, marker) in [
        (None, "G0 Z3"),
        (
            Some(r#"{"lift":{"kind":"servo","pen_up_pwm":35,"pen_down_pwm":95,"dwell_ms":120}}"#),
            "M3 S95",
        ),
    ] {
        let mut fields = vec![
            ("preview", "false"),
            ("pdf_save", "false"),
            ("text", base_text),
            ("width", "420"),
            ("height", "315"),
            ("seed", "0"),
            ("writerstudio", r#"{"width_mm":148,"page":2}"#),
            ("plotter_format", "gcode"),
        ];
        if let Some(cfg) = extra {
            fields.push(("plotter_gcode", cfg));
        }
        let id = generate(&s, &fields).await;
        let resp = s
            .router()
            .oneshot(
                Request::builder()
                    .uri(format!("/api/generate_handwriting/task/{id}/result"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        assert_eq!(resp.headers()["content-type"], "text/plain; charset=utf-8");
        assert_eq!(
            header(resp.headers(), "content-disposition"),
            Some("attachment; filename=panache.gcode")
        );
        let bytes = axum::body::to_bytes(resp.into_body(), 24 * 1024 * 1024)
            .await
            .unwrap();
        let text = std::str::from_utf8(&bytes).unwrap();
        assert!(text.contains("G21") && text.contains(marker) && text.contains("M2"));
    }

    let hpgl_id = generate(
        &s,
        &[
            ("preview", "false"),
            ("pdf_save", "false"),
            ("text", base_text),
            ("width", "420"),
            ("height", "315"),
            ("seed", "0"),
            ("writerstudio", r#"{"width_mm":148,"page":2}"#),
            ("plotter_format", "hpgl"),
            (
                "plotter_hpgl",
                r#"{"velocity_cm_s":16,"force":4,"park_mm":[10,20],"pen_carousel":true}"#,
            ),
        ],
    )
    .await;
    let resp = s
        .router()
        .oneshot(
            Request::builder()
                .uri(format!("/api/generate_handwriting/task/{hpgl_id}/result"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(
        resp.headers()["content-type"],
        "application/vnd.hp-hpgl; charset=utf-8"
    );
    assert_eq!(
        header(resp.headers(), "content-disposition"),
        Some("attachment; filename=panache.hpgl")
    );
    let hpgl_bytes = axum::body::to_bytes(resp.into_body(), 24 * 1024 * 1024)
        .await
        .unwrap();
    let hpgl = std::str::from_utf8(&hpgl_bytes).unwrap();
    assert!(hpgl.starts_with("IN;\nVS16;\nFS4;\nSP1;\n") && hpgl.ends_with("PU400,800;\nSP0;\n"));
}

#[tokio::test]
async fn imports_selected_pdf_page() {
    let (_dir, s) = setup();
    let mut pdf = export::PdfExport::new();
    pdf.add(&image_for_test()).unwrap();
    let bytes = pdf.finish();
    let (status, data) = send(
        &s,
        "/api/pdfpageprocess",
        &[("pageIndex", "0"), ("mode", "fill")],
        Some(("file", "paper.pdf", &bytes)),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{data}");
    assert_eq!(data["pageCount"], 1);
    assert_eq!(data["pageIndex"], 0);
    assert!(data["backgroundPng"].as_str().unwrap().starts_with("iVBOR"));
    let (status, data) = send(
        &s,
        "/api/pdfpageprocess",
        &[("pageIndex", "1")],
        Some(("file", "paper.pdf", &bytes)),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(data["error_code"], "invalid_parameter");
}

#[tokio::test]
async fn imports_complex_word_through_the_http_document_endpoint() {
    let (_dir, s) = setup();
    let bytes =
        include_bytes!("../../../handwriting-core/tests/fixtures/documents/complex-word.docx");
    let (status, data) = send(
        &s,
        "/api/textfileprocess",
        &[],
        Some(("file", "复杂文档.DOCX", bytes)),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{data}");
    let text = data["text"].as_str().unwrap();
    assert!(text.contains("(a+b)/(c)"), "{text}");
    assert!(text.find("表格之前").unwrap() < text.find("合并表头").unwrap());
    assert!(text.find("合并表头").unwrap() < text.find("表格之后").unwrap());
    assert!(!text.contains("已删除内容"));

    let bytes = include_bytes!(
        "../../../handwriting-core/tests/fixtures/documents/stem/stem-homework.docx"
    );
    let (status, data) = send(
        &s,
        "/api/textfileprocess",
        &[],
        Some(("file", "stem-homework.docx", bytes)),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{data}");
    assert_eq!(data["warnings"], serde_json::json!([]));
    let text = data["text"].as_str().unwrap();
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
    let image = imaging::decode(&image_bytes, &handwriting_core::Limits::default()).unwrap();
    assert_eq!((image.width(), image.height()), (660, 210));

    let bytes = include_bytes!(
        "../../../handwriting-core/tests/fixtures/documents/stem/unsupported-word-image.docx"
    );
    let (status, data) = send(
        &s,
        "/api/textfileprocess",
        &[],
        Some(("file", "unsupported-word-image.docx", bytes)),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{data}");
    assert_eq!(data["text"], "kept body");
    assert_eq!(
        data["warnings"],
        serde_json::json!(["unsupported_word_image"])
    );

    let mut scan = export::PdfExport::new();
    scan.add(&image_for_test()).unwrap();
    let (status, data) = send(
        &s,
        "/api/textfileprocess",
        &[],
        Some(("file", "scan.pdf", &scan.finish())),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{data}");
    assert_eq!(data["error_code"], "no_document_text");
}

#[tokio::test]
async fn uploads_text_and_background_identification() {
    let (_dir, s) = setup();
    let (status, data) = send(
        &s,
        "/api/textfileprocess",
        &[],
        Some(("file", "t.txt", "你好 Rust".as_bytes())),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(data["text"], "你好 Rust");
    let mut image = image_for_test();
    let bytes = export::png(&image).unwrap();
    let (status, data) = send(
        &s,
        "/api/imagefileprocess",
        &[],
        Some(("file", "page.png", &bytes)),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{data}");
    assert_eq!(data["lineSpacing"], 40);
    let tilted = image::RgbaImage::from_fn(400, 500, |x, y| {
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
    let bytes = export::png(&tilted).unwrap();
    let expected = imaging::identify(&image::DynamicImage::ImageRgba8(tilted)).unwrap();
    let (status, data) = send(
        &s,
        "/api/imagefileprocess",
        &[],
        Some(("file", "tilted.png", &bytes)),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let wire_expected: serde_json::Value =
        serde_json::from_slice(&serde_json::to_vec(&expected).unwrap()).unwrap();
    assert_eq!(data, wire_expected);
    assert!(data["correctedBackground"].as_str().unwrap().len() > 100);
    image.fill(255);
    let bytes = export::png(&image).unwrap();
    let (status, data) = send(
        &s,
        "/api/imagefileprocess",
        &[],
        Some(("file", "blank.png", &bytes)),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(data["error_code"], "identification_unreliable");
}
fn image_for_test() -> image::RgbaImage {
    let mut image = image::RgbaImage::from_pixel(300, 400, image::Rgba([255, 255, 255, 255]));
    for y in (40..360).step_by(40) {
        for yy in y..y + 4 {
            for x in 30..270 {
                image[(x, yy)] = image::Rgba([0, 0, 0, 255]);
            }
        }
    }
    image
}

#[tokio::test]
async fn server_lists_svg_fonts_exports_native_plotter_json_and_allows_textless_calibration() {
    let dir = tempfile::tempdir().unwrap();
    let font_dir = dir.path().join("fonts");
    std::fs::create_dir_all(&font_dir).unwrap();
    let bundled = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/font_assets");
    std::fs::copy(bundled.join("霞鹜文楷.ttf"), font_dir.join("霞鹜文楷.ttf")).unwrap();
    let svg_font = br#"<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg">
  <defs>
    <font id="MiniEMS" horiz-adv-x="500">
      <font-face font-family="MiniEMS" units-per-em="1000" ascent="800" descent="-200"/>
      <glyph unicode="A" horiz-adv-x="600" d="M 50 0 L 300 700 L 550 0 M 150 280 L 450 280"/>
      <glyph unicode="B" horiz-adv-x="600" d="M 80 0 L 80 700 L 400 700 L 480 560 L 400 380 L 80 380 L 430 380 L 520 200 L 430 0 Z"/>
      <glyph unicode=" " horiz-adv-x="300"/>
    </font>
  </defs>
</svg>"#;
    std::fs::write(font_dir.join("aaa-mini.svg"), svg_font).unwrap();
    std::fs::write(
        font_dir.join("not-a-font.svg"),
        b"<svg xmlns=\"http://www.w3.org/2000/svg\"><circle cx=\"5\" cy=\"5\" r=\"4\"/></svg>",
    )
    .unwrap();

    let s = Server::new(Config {
        data_dir: dir.path().join("data"),
        font_dir: FontDirectory::Plain(font_dir),
        ..Config::default()
    })
    .unwrap();

    let (status, body) = call(&s, "/api/fonts_info").await;
    assert_eq!(status, StatusCode::OK);
    let fonts: Vec<String> = serde_json::from_slice(&body).unwrap();
    assert!(fonts.contains(&"aaa-mini.svg".to_owned()), "{fonts:?}");
    assert!(fonts.contains(&"霞鹜文楷.ttf".to_owned()), "{fonts:?}");
    assert!(!fonts.contains(&"not-a-font.svg".to_owned()), "{fonts:?}");

    let json_id = generate(
        &s,
        &[
            ("preview", "false"),
            ("pdf_save", "false"),
            ("font_option", "aaa-mini.svg"),
            ("text", "AB AB"),
            ("width", "420"),
            ("height", "240"),
            ("seed", "0"),
            (
                "writerstudio",
                r#"{"width_mm":148,"pen_mm":0.35,"mode":"hybrid","page":1}"#,
            ),
            ("plotter_format", "json"),
        ],
    )
    .await;
    let (status, bytes) = call(
        &s,
        &format!("/api/generate_handwriting/task/{json_id}/result"),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let payload: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    let page = &payload["pages"][0]["stats"];
    assert!(page["native_strokes"].as_u64().unwrap() > 0, "{page}");
    assert_eq!(page["centerline_strokes"].as_u64(), Some(0), "{page}");

    let (status, bad) = send(
        &s,
        "/api/generate_handwriting",
        &[
            ("preview", "false"),
            ("writerstudio", r#"{"width_mm":148,"page":1}"#),
            ("plotter_format", "gcode"),
        ],
        None,
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{bad}");

    let (status, cal_res) = send(
        &s,
        "/api/generate_handwriting",
        &[
            ("preview", "false"),
            ("pdf_save", "false"),
            ("width", "420"),
            ("height", "594"),
            ("plotter_calibration", "true"),
            ("writerstudio", r#"{"width_mm":148,"pen_mm":0.35,"page":1}"#),
            ("plotter_format", "gcode"),
        ],
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{cal_res}");
    let cal_id = cal_res["task_id"].as_str().unwrap();
    let cal_path = format!("/api/generate_handwriting/task/{cal_id}");
    tokio::time::timeout(Duration::from_secs(30), async {
        loop {
            let (_, data) = call(&s, &cal_path).await;
            let state: serde_json::Value = serde_json::from_slice(&data).unwrap();
            match state["task_status"].as_str() {
                Some("completed") => break,
                Some("pending" | "processing") => {
                    tokio::time::sleep(Duration::from_millis(50)).await
                }
                _ => panic!("calibration task failed: {state}"),
            }
        }
    })
    .await
    .unwrap();
    let (status, gcode) = call(&s, &format!("{cal_path}/result")).await;
    assert_eq!(status, StatusCode::OK);
    let gcode_text = std::str::from_utf8(&gcode).unwrap();
    assert!(gcode_text.contains("G21"), "{gcode_text}");
    assert!(gcode_text.contains("G90"), "{gcode_text}");
    assert!(gcode_text.contains("G1 "), "{gcode_text}");

    // Empty text with plotter_calibration=true must also succeed.
    let (status, empty_cal) = send(
        &s,
        "/api/generate_handwriting",
        &[
            ("text", ""),
            ("preview", "false"),
            ("pdf_save", "false"),
            ("width", "420"),
            ("height", "594"),
            ("plotter_calibration", "true"),
            ("writerstudio", r#"{"width_mm":148,"pen_mm":0.35,"page":1}"#),
            ("plotter_format", "gcode"),
        ],
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{empty_cal}");

    // Omitting font_option when aaa-mini.svg sorts first must still pick the non-SVG TTF default.
    let (status, default_res) = send(
        &s,
        "/api/generate_handwriting",
        &[
            ("preview", "false"),
            ("pdf_save", "false"),
            ("text", "A"),
            ("font_size", "24"),
            ("line_spacing", "36"),
            ("width", "420"),
            ("height", "240"),
            ("left_margin", "10"),
            ("right_margin", "10"),
            ("top_margin", "10"),
            ("bottom_margin", "10"),
            ("seed", "0"),
            (
                "writerstudio",
                r#"{"width_mm":148,"pen_mm":0.35,"mode":"hybrid","page":1}"#,
            ),
            ("plotter_format", "json"),
        ],
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{default_res}");
    let default_id = default_res["task_id"].as_str().unwrap();
    let default_path = format!("/api/generate_handwriting/task/{default_id}");
    tokio::time::timeout(Duration::from_secs(30), async {
        loop {
            let (_, data) = call(&s, &default_path).await;
            let state: serde_json::Value = serde_json::from_slice(&data).unwrap();
            match state["task_status"].as_str() {
                Some("completed") => break,
                Some("pending" | "processing") => {
                    tokio::time::sleep(Duration::from_millis(50)).await
                }
                _ => panic!("default font task failed: {state}"),
            }
        }
    })
    .await
    .unwrap();
    let (status, default_bytes) = call(&s, &format!("{default_path}/result")).await;
    assert_eq!(status, StatusCode::OK);
    let default_json: serde_json::Value = serde_json::from_slice(&default_bytes).unwrap();
    assert!(
        default_json["pages"][0]["stats"]["centerline_strokes"]
            .as_u64()
            .unwrap()
            > 0,
        "omitted font_option should select TTF default, got {}",
        default_json["pages"][0]["stats"]
    );
}
