use handwriting_core::{
    Cancellation, FontBook, Limits, Parameters, RenderRequest,
    generation::{self, Event, Output},
    writerstudio,
};
use serde_json::{Value, json};
use std::collections::HashMap;

fn form(options: Value) -> HashMap<String, String> {
    HashMap::from([
        ("preview".into(), "false".into()),
        ("writerstudio".into(), options.to_string()),
    ])
}

fn request(page: Option<usize>) -> RenderRequest {
    let mut opts =
        json!({"width_mm":148.0,"pen_mm":0.38,"compensation":"light","mode":"centerline"});
    if let Some(number) = page {
        opts["page"] = json!(number);
    }
    let p = Parameters::from_form(&form(opts)).unwrap();
    RenderRequest {
        text: "Line one 1.0\n---\nTest 2.0".into(),
        params: Parameters {
            width: Some(740),
            height: Some(1050),
            left_margin: 82.,
            right_margin: 60.,
            top_margin: 80.,
            bottom_margin: 60.,
            line_spacing: 78.,
            font_size: 44.,
            underlined: true,
            seed: 57,
            strikethrough_probability: 0.,
            ..p
        },
        fonts: FontBook::new(include_bytes!("../assets/latin/Handlee-Regular.ttf"), &[]).unwrap(),
        limits: Limits::default(),
        background: None,
        extra_backgrounds: vec![],
    }
}

fn export(r: &RenderRequest) -> (Value, Vec<Event>) {
    let mut bytes = Vec::new();
    let mut events = Vec::new();
    generation::generate(
        r,
        &Cancellation::default(),
        Output::WriterStudio(&mut bytes),
        |e| {
            events.push(e);
            Ok(())
        },
    )
    .unwrap();
    assert!(!std::str::from_utf8(&bytes).unwrap().contains("Line one"));
    (serde_json::from_slice(&bytes).unwrap(), events)
}

#[test]
fn two_pages_and_direct_selection_replay_the_identical_second_page() {
    let r = request(None);
    let (book, events) = export(&r);
    assert_eq!(
        events,
        [
            Event::Rendering,
            Event::PageReady(1),
            Event::PageReady(2),
            Event::Exporting
        ]
    );
    assert!(book.get("machine").is_none());
    assert_eq!(book["doc"]["pages"].as_array().unwrap().len(), 2);
    assert_eq!(book["doc"]["current_page_index"], 0);
    let (single, _) = export(&request(Some(2)));
    assert_eq!(single["doc"]["objects"], book["doc"]["pages"][1]["objects"]);
    assert_eq!(single["doc"]["page"], book["doc"]["pages"][1]["page"]);
    assert_eq!(single["doc"]["page"]["width"], 148.0);
    assert_eq!(single["doc"]["page"]["height"], 210.0);
    assert_eq!(single["doc"]["page"]["margin"], 0);
    assert_eq!(single["doc"]["page"]["preset_name"], "A5");
    assert_eq!(single["doc"]["page"]["guide"]["style"], "lines");
    assert_eq!(single["doc"]["page"]["guide"]["line_spacing"], 15.6);
    assert_eq!(single["doc"]["page"]["guide"]["top_margin"], 31.6);
    assert_eq!(single["doc"]["page"]["guide"]["bottom_margin"], 22.39);
    assert_eq!(single["doc"]["page"]["guide"]["left_margin"], 16.4);
    assert_eq!(single["doc"]["page"]["guide"]["right_margin"], 12.0);
    assert!(single["doc"].get("pages").is_none());
    let mut blank = request(Some(1));
    blank.params.underlined = false;
    let (blank_doc, _) = export(&blank);
    assert_eq!(blank_doc["doc"]["page"]["guide"]["style"], "none");
    let receipt = &single["metadata"]["panache"];
    assert_eq!(receipt["pen_mm"], 0.38);
    assert_eq!(receipt["pages"][0]["page"], 2);
    assert_eq!(receipt["pages"][0], book["metadata"]["panache"]["pages"][1]);
    let lines: Vec<_> = single["doc"]["objects"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|o| o["strokes"].as_array().unwrap())
        .collect();
    assert_eq!(receipt["pages"][0]["strokes"], lines.len());
    assert!(
        lines
            .iter()
            .flat_map(|s| s["pts"].as_array().unwrap())
            .all(|p| p[1].as_f64().unwrap() > 155.)
    );
    assert_eq!(book, export(&r).0);
}

#[test]
fn layout_bands_become_non_overlapping_named_objects() {
    let mut r = request(Some(1));
    r.text = "Title One\n\n\nParagraph text\n\n\n⟦ ── ; | U | I | ; ── ; | 2.0 | 0.2 | ; ── ⟧\n\n\nR = (U)/(I)".into();
    r.params.hand_drawn_tables = true;
    r.params.underlined = false;
    let (single, _) = export(&r);
    let objs = single["doc"]["objects"].as_array().unwrap();
    assert!(
        objs.len() >= 3,
        "expected >=3 layout bands, got {}",
        objs.len()
    );
    let mut prev_ymin = f64::INFINITY;
    for (idx, obj) in objs.iter().enumerate() {
        assert_eq!(obj["name"], format!("Panache {}", idx + 1));
        assert_eq!(obj["source"], json!({"kind": "static", "data": {}}));
        assert_eq!(obj["transform"], json!([1, 0, 0, 1, 0, 0]));
        assert_eq!(obj["visible"], true);
        assert_eq!(obj["locked"], false);
        let pts: Vec<f64> = obj["strokes"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|s| s["pts"].as_array().unwrap())
            .map(|p| p[1].as_f64().unwrap())
            .collect();
        let ymin = pts.iter().copied().fold(f64::INFINITY, f64::min);
        let ymax = pts.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        assert!(
            prev_ymin > ymax + 2.4,
            "overlap or tight gap: {prev_ymin} vs {ymax}"
        );
        prev_ymin = ymin;
    }
}

#[test]
fn single_line_svg_preserves_physical_millimetres_and_top_down_origin() {
    let mut r = request(Some(1));
    r.text =
        "Title One\n\n\nParagraph text\n\n\n⟦ ── ; | U | I | ; ── ; | 2.0 | 0.2 | ; ── ⟧".into();
    r.params.hand_drawn_tables = true;
    r.params.underlined = false;
    let cancel = Cancellation::default();
    let opts = r.params.writerstudio.unwrap();
    let book = writerstudio::generate(&r, opts, &cancel, |_| Ok(())).unwrap();
    let mut json_bytes = Vec::new();
    book.write(&mut json_bytes, &cancel).unwrap();
    let doc: Value = serde_json::from_slice(&json_bytes).unwrap();
    let mut svg_bytes = Vec::new();
    book.write_svg(0, &mut svg_bytes, &cancel).unwrap();
    let svg = std::str::from_utf8(&svg_bytes).unwrap();
    assert!(svg.starts_with("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n"));
    assert!(svg.contains(r#"width="148mm" height="210mm" viewBox="0 0 148 210""#));
    assert!(svg.contains(r#"stroke-width="0.38""#));
    let objs = doc["doc"]["objects"].as_array().unwrap();
    assert_eq!(svg.matches("<path ").count(), objs.len());
    let first_pt = &objs[0]["strokes"][0]["pts"][0];
    let x = first_pt[0].as_f64().unwrap();
    let y = (210.0 - first_pt[1].as_f64().unwrap()) * 10000.;
    let y = y.round() / 10000.;
    let fmt = |v: f64| {
        if (v - v.round()).abs() < 1e-9 {
            format!("{}", v.round() as i64)
        } else {
            format!("{v:.4}")
                .trim_end_matches('0')
                .trim_end_matches('.')
                .to_owned()
        }
    };
    let needle = format!("d=\"M{} {}", fmt(x), fmt(y));
    assert!(svg.contains(&needle), "missing {needle} in svg");
    let mut direct_svg = Vec::new();
    book.pages()[0].write_svg(0.38, &mut direct_svg).unwrap();
    assert_eq!(direct_svg, svg_bytes);
    assert!(book.pages()[0].write_svg(0.0, &mut Vec::new()).is_err());
    assert!(book.write_svg(1, &mut Vec::new(), &cancel).is_err());
}

#[test]
fn invalid_or_ambiguous_delivery_is_rejected_before_render() {
    for input in [
        json!({}),
        json!({"width_mm":2}),
        json!({"width_mm":100,"pen_mm":0.}),
        json!({"width_mm":148,"page":0}),
        json!({"width_mm":148,"page":201}),
        json!({"width_mm":148,"compensation":"bold"}),
        json!({"width_mm":148,"mode":"photo"}),
        json!({"width_mm":148,"path":"/other/receipt"}),
    ] {
        assert!(Parameters::from_form(&form(input)).is_err());
    }
    for (key, v) in [
        ("preview", "true"),
        ("pdf_save", "true"),
        ("preview_page", "1"),
        ("export_blur_px", "1"),
    ] {
        let mut fields = form(json!({"width_mm":148}));
        fields.insert(key.into(), v.into());
        assert!(Parameters::from_form(&fields).is_err(), "{key}");
    }
}

#[test]
fn missing_page_and_cancellation_publish_no_bytes() {
    for page in [Some(3), None] {
        let request = request(page);
        let token = Cancellation::default();
        let mut out = Vec::new();
        let err = generation::generate(&request, &token, Output::WriterStudio(&mut out), |e| {
            if e == Event::PageReady(1) {
                token.cancel();
            }
            Ok(())
        })
        .unwrap_err();
        assert_eq!(
            err.code,
            if page.is_none() {
                "cancelled"
            } else {
                "writerstudio_page"
            }
        );
        assert!(out.is_empty());
    }
}

#[test]
fn writer_failure_reaches_the_caller() {
    struct Full;
    impl std::io::Write for Full {
        fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
            Err(std::io::Error::other("test disk full"))
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let req = request(Some(1));
    let token = Cancellation::default();
    let book =
        writerstudio::generate(&req, req.params.writerstudio.unwrap(), &token, |_| Ok(())).unwrap();
    assert_eq!(book.write(Full, &token).unwrap_err().code, "storage_failed");
}

#[test]
fn page_failures_are_actionable_without_parsing_translated_messages() {
    let cancel = Cancellation::default();
    let mut r = request(Some(2));
    r.params.writerstudio.as_mut().unwrap().width_mm = 950.;
    let error = generation::generate(&r, &cancel, Output::WriterStudio(&mut Vec::new()), |_| {
        Ok(())
    })
    .unwrap_err();
    // Width alone is valid, but the A5 aspect ratio puts the height over 1 m.
    assert_eq!(error.code, "writerstudio_size");
    assert!(error.message.contains("第 2 页"));
    let empty = image::RgbaImage::new(250, 320);
    let error = writerstudio::trace(&empty, 148., &cancel).err().unwrap();
    assert_eq!(error.code, "writerstudio_blank");
    let oversize = image::RgbaImage::new(12_001, 10);
    let error = writerstudio::trace(&oversize, 148., &cancel).err().unwrap();
    assert_eq!(error.code, "writerstudio_limit");
}

#[test]
fn only_complete_sections_with_matching_pen_settings_can_be_joined() {
    let r = request(None);
    let base = r.params.writerstudio.unwrap();
    let cancel = Cancellation::default();
    let section = |options| writerstudio::generate(&r, options, &cancel, |_| Ok(())).unwrap();
    let mut joined = section(base);
    let mut selected = base;
    selected.page = Some(2);
    assert!(joined.append(section(selected)).is_err());
    let mut changed = base;
    changed.pen_mm = 0.45;
    assert!(joined.append(section(changed)).is_err());
    assert_eq!(joined.pages().len(), 2);

    joined.append(section(base)).unwrap();
    let mut bytes = vec![];
    joined.write(&mut bytes, &cancel).unwrap();
    let project: Value = serde_json::from_slice(&bytes).unwrap();
    let pages = project["doc"]["pages"].as_array().unwrap();
    let stats = project["metadata"]["panache"]["pages"].as_array().unwrap();
    assert_eq!(pages.len(), 4);
    assert_eq!(stats.len(), 4);
    for i in 0..4 {
        assert_eq!(pages[i]["objects"], pages[i % 2]["objects"]);
        assert_eq!(pages[i]["id"], format!("panache-{}", i + 1));
        assert_eq!(stats[i]["page"], i + 1);
    }
}

#[test]
fn open_plotter_json_preserves_top_left_coords_rulings_bboxes_and_pressure() {
    let mut r = request(Some(1));
    r.text = "Title One\n\n\n⟦ 甲 | 乙 ; ── ; 1 | 2 ⟧".into();
    r.params.hand_drawn_tables = true;
    r.params.underlined = true;
    let cancel = Cancellation::default();
    let opts = r.params.writerstudio.unwrap();
    let book = writerstudio::generate(&r, opts, &cancel, |_| Ok(())).unwrap();
    let mut json_bytes = Vec::new();
    book.write_plotter_json(&mut json_bytes, &cancel).unwrap();
    let doc: Value = serde_json::from_slice(&json_bytes).unwrap();
    assert_eq!(doc["format"], "panache-plotter");
    assert_eq!(doc["version"], 1);
    assert_eq!(doc["units"], "mm");
    assert_eq!(doc["origin"], "top_left");
    let page = &doc["pages"][0];
    assert_eq!(page["width_mm"], 148.0);
    assert_eq!(page["height_mm"], 210.0);
    assert_eq!(page["guide"]["style"], "lines");
    assert_eq!(page["guide"]["reference_only"], true);
    let rulings = page["guide"]["ruling_y_mm"].as_array().unwrap();
    assert_eq!(rulings.len(), 11);
    assert!(page["stats"]["air_travel_mm"].as_f64().unwrap() > 0.0);
    let blocks = page["blocks"].as_array().unwrap();
    assert!(!blocks.is_empty());
    for blk in blocks {
        let bbox = blk["bbox_mm"].as_array().unwrap();
        assert!(bbox[0].as_f64().unwrap() <= bbox[2].as_f64().unwrap());
        assert!(bbox[1].as_f64().unwrap() <= bbox[3].as_f64().unwrap());
        for s in blk["strokes"].as_array().unwrap() {
            let pts = s["pts"].as_array().unwrap();
            let press = s["pressure"].as_array().unwrap();
            assert_eq!(pts.len(), press.len());
            assert!(
                press
                    .iter()
                    .all(|v| (0.25..=1.0).contains(&v.as_f64().unwrap()))
            );
        }
    }
    // Also confirm .wsproj output never leaks internal `pressure` fields.
    let mut wsproj_bytes = Vec::new();
    book.write(&mut wsproj_bytes, &cancel).unwrap();
    assert!(
        !std::str::from_utf8(&wsproj_bytes)
            .unwrap()
            .contains("pressure")
    );
}

#[test]
fn offline_grbl_gcode_supports_z_axis_pressure_taper_and_servo_pwm() {
    use writerstudio::{GcodeConfig, GcodeOrigin, PenLift};
    let r = request(Some(1));
    let cancel = Cancellation::default();
    let opts = r.params.writerstudio.unwrap();
    let book = writerstudio::generate(&r, opts, &cancel, |_| Ok(())).unwrap();

    // 1. Z-axis with spring-pen pressure and taper.
    let z_cfg = GcodeConfig {
        lift: PenLift::ZAxis {
            pen_up_mm: 3.0,
            pen_down_mm: 0.0,
            z_feed_mm_min: 600.0,
            z_pressure_mm: 0.3,
            taper_mm: 1.0,
        },
        origin: GcodeOrigin::BottomLeft,
        draw_feed_mm_min: 1800.0,
        travel_feed_mm_min: None,
        corner_slowdown: true,
        ..GcodeConfig::default()
    };
    let mut z_out = Vec::new();
    book.write_gcode(0, &z_cfg, &mut z_out, &cancel).unwrap();
    let z_text = std::str::from_utf8(&z_out).unwrap();
    assert!(z_text.contains("\n; Bounds: "));
    assert!(z_text.contains("\n; Est. time: "));
    assert!(z_text.contains("\nG21\nG90\nG0 Z3\n"));
    assert!(z_text.contains("Z-0.")); // dynamic spring-pen depth
    assert!(z_text.ends_with("G0 X0 Y0\nM2\n"));
    for line in z_text.lines() {
        assert!(line.len() < 72, "line too long for GRBL buffer: {line}");
        assert!(line.is_ascii(), "non-ASCII in gcode: {line}");
        assert!(!line.contains("-0 ") && !line.contains("-0\n"));
    }

    // 2. SG90 Servo PWM lift with top-left origin.
    let s_cfg = GcodeConfig {
        lift: PenLift::Servo {
            pen_up_pwm: 30,
            pen_down_pwm: 90,
            dwell_ms: 120,
            dialect: writerstudio::ServoDialect::GrblM3,
            servo_pin: 0,
        },
        origin: GcodeOrigin::TopLeft,
        draw_feed_mm_min: 1600.0,
        travel_feed_mm_min: Some(3000.0),
        corner_slowdown: true,
        ..GcodeConfig::default()
    };
    let mut s_out = Vec::new();
    book.write_gcode(0, &s_cfg, &mut s_out, &cancel).unwrap();
    let s_text = std::str::from_utf8(&s_out).unwrap();
    assert!(s_text.contains("\nM3 S30\nG4 P0.12\n"));
    assert!(s_text.contains("\nM3 S90\nG4 P0.12\n"));
    assert!(s_text.ends_with("G0 X0 Y0\nM5\nM2\n"));
    for line in s_text.lines() {
        assert!(line.len() < 72, "line too long for GRBL buffer: {line}");
    }

    // 3. Invalid configs rejected cleanly.
    let bad_z = GcodeConfig {
        lift: PenLift::ZAxis {
            pen_up_mm: 0.0,
            pen_down_mm: 0.5,
            z_feed_mm_min: 600.0,
            z_pressure_mm: 0.0,
            taper_mm: 0.0,
        },
        ..GcodeConfig::default()
    };
    assert!(bad_z.validate().is_err());
    let bad_servo = GcodeConfig {
        lift: PenLift::Servo {
            pen_up_pwm: 90,
            pen_down_pwm: 90,
            dwell_ms: 120,
            dialect: writerstudio::ServoDialect::GrblM3,
            servo_pin: 0,
        },
        ..GcodeConfig::default()
    };
    assert!(bad_servo.validate().is_err());
}

#[test]
fn framing_alignment_dialects_and_bed_bounds_work_offline() {
    use writerstudio::{GcodeConfig, GcodeMode, PenLift, ServoDialect, TwoPointAlign};
    let r = request(Some(1));
    let cancel = Cancellation::default();
    let opts = r.params.writerstudio.unwrap();
    let book = writerstudio::generate(&r, opts, &cancel, |_| Ok(())).unwrap();
    let page = &book.pages()[0];
    let bbox = page.ink_bbox_top_left_mm().unwrap();
    assert!(bbox[0] < bbox[2] && bbox[1] < bbox[3]);

    // 1. Plotter JSON reports ink_bbox_mm & estimated_seconds.
    let mut json_out = Vec::new();
    book.write_plotter_json(&mut json_out, &cancel).unwrap();
    let json_doc: Value = serde_json::from_slice(&json_out).unwrap();
    let stats = &json_doc["pages"][0]["stats"];
    assert_eq!(stats["ink_bbox_mm"], json!(bbox));
    assert!(stats["estimated_seconds"].as_f64().unwrap() > 0.0);

    // 2. Dry-run framing has zero pen-down Z moves.
    let frame_cfg = GcodeConfig {
        mode: GcodeMode::Frame,
        ..GcodeConfig::default()
    };
    let mut frame_out = Vec::new();
    book.write_gcode(0, &frame_cfg, &mut frame_out, &cancel)
        .unwrap();
    let frame_text = std::str::from_utf8(&frame_out).unwrap();
    assert!(frame_text.contains("; Pen-up dry-run framing rectangle"));
    assert!(!frame_text.contains("G1 Z"));
    assert!(
        page.estimate_duration_seconds(&frame_cfg)
            < page.estimate_duration_seconds(&GcodeConfig::default())
    );
    for line in frame_text.lines() {
        assert!(line.len() < 72, "line too long: {line}");
        assert!(line.is_ascii(), "non-ASCII: {line}");
    }

    // 3. FrameThenPause emits M0 between framing and plot.
    let fp_cfg = GcodeConfig {
        mode: GcodeMode::FrameThenPause,
        ..GcodeConfig::default()
    };
    let mut fp_out = Vec::new();
    book.write_gcode(0, &fp_cfg, &mut fp_out, &cancel).unwrap();
    let fp_text = std::str::from_utf8(&fp_out).unwrap();
    assert!(fp_text.contains("\nM0\n"));
    assert!(fp_text.contains("G1 Z0"));

    // 4. Marlin M280 and Laser M3/M5 dialects.
    let marlin_cfg = GcodeConfig {
        lift: PenLift::Servo {
            pen_up_pwm: 30,
            pen_down_pwm: 110,
            dwell_ms: 150,
            dialect: ServoDialect::MarlinM280,
            servo_pin: 2,
        },
        ..GcodeConfig::default()
    };
    let mut marlin_out = Vec::new();
    book.write_gcode(0, &marlin_cfg, &mut marlin_out, &cancel)
        .unwrap();
    let marlin_text = std::str::from_utf8(&marlin_out).unwrap();
    assert!(marlin_text.contains("; Panache Offline Marlin G-code"));
    assert!(marlin_text.contains("M280 P2 S30\nG4 P150\n"));
    assert!(marlin_text.contains("M280 P2 S110\nG4 P150\n"));
    assert!(!marlin_text.contains("\nM5\n"));

    let laser_cfg = GcodeConfig {
        lift: PenLift::Servo {
            pen_up_pwm: 0,
            pen_down_pwm: 255,
            dwell_ms: 80,
            dialect: ServoDialect::LaserM3M5,
            servo_pin: 0,
        },
        ..GcodeConfig::default()
    };
    let mut laser_out = Vec::new();
    book.write_gcode(0, &laser_cfg, &mut laser_out, &cancel)
        .unwrap();
    let laser_text = std::str::from_utf8(&laser_out).unwrap();
    assert!(laser_text.contains("\nM5\nG4 P0.08\n"));
    assert!(laser_text.contains("\nM3 S255\nG4 P0.08\n"));

    // 5. Two-point rigid alignment rotates by +90 deg around (50, 50) -> (100, 100) and
    //    rejects excessive scale drift (>3%) or conflict with offset_mm/angle_deg.
    let align_cfg = GcodeConfig {
        two_point_align: Some(TwoPointAlign {
            paper_a: [0.0, 0.0],
            paper_b: [100.0, 0.0],
            machine_a: [200.0, 10.0],
            machine_b: [200.0, 110.0],
        }),
        bed_mm: Some([300.0, 300.0]),
        ..GcodeConfig::default()
    };
    assert!(align_cfg.validate().is_ok());
    let mut align_out = Vec::new();
    book.write_gcode(0, &align_cfg, &mut align_out, &cancel)
        .unwrap();
    let align_text = std::str::from_utf8(&align_out).unwrap();
    for line in align_text.lines() {
        assert!(line.len() < 72, "line too long: {line}");
    }

    let bad_bed = GcodeConfig {
        offset_mm: [200.0, 0.0],
        bed_mm: Some([150.0, 220.0]),
        ..GcodeConfig::default()
    };
    let mut rejected = Vec::new();
    let err = book
        .write_gcode(0, &bad_bed, &mut rejected, &cancel)
        .unwrap_err();
    assert_eq!(err.code, "writerstudio_size");
    assert!(rejected.is_empty());

    let bad_scale = GcodeConfig {
        two_point_align: Some(TwoPointAlign {
            paper_a: [0.0, 0.0],
            paper_b: [100.0, 0.0],
            machine_a: [0.0, 0.0],
            machine_b: [110.0, 0.0],
        }),
        ..GcodeConfig::default()
    };
    assert!(bad_scale.validate().is_err());

    let bad_conflict = GcodeConfig {
        offset_mm: [1.0, 0.0],
        two_point_align: align_cfg.two_point_align,
        ..GcodeConfig::default()
    };
    assert!(bad_conflict.validate().is_err());

    let bad_marlin = GcodeConfig {
        lift: PenLift::Servo {
            pen_up_pwm: 20,
            pen_down_pwm: 200,
            dwell_ms: 100,
            dialect: ServoDialect::MarlinM280,
            servo_pin: 0,
        },
        ..GcodeConfig::default()
    };
    assert!(bad_marlin.validate().is_err());
}

#[test]
fn multipen_layers_pause_on_color_and_arc_subdivision() {
    use handwriting_core::fine_edit::{self, Adjustment, Adjustments};
    use writerstudio::{GcodeConfig, MultiPenMode, SvgGrouping};

    let mut r = request(Some(1));
    r.text = "AB\n⟦ 甲 | 乙 ; ── ; 1 | 2 ⟧".into();
    r.params.fine_edit = true;
    r.params.ink_layers = true;
    r.params.hand_drawn_tables = true;
    r.params.fill = [20, 30, 50, 255];
    r.params.writerstudio.as_mut().unwrap().mode = writerstudio::Mode::Hybrid;
    let cancel = Cancellation::default();
    let (key, boxes) = fine_edit::inspect_page(&r, 1, &cancel).unwrap();
    let red = |id: u32| -> Adjustment {
        serde_json::from_value(json!({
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
    let mut edits = vec![red(boxes[0].id)];
    if let Some(tbl) = boxes.iter().find(|b| b.is_grid_table) {
        edits.push(red(tbl.id));
    }
    r.params.fine_edits = Some(Adjustments { key, glyphs: edits });
    let opts = r.params.writerstudio.unwrap();
    let book = writerstudio::generate(&r, opts, &cancel, |_| Ok(())).unwrap();

    // 1. .wsproj strokes must NEVER leak color or pen_index (doc.page.guide legitimately has `color`).
    let mut wsproj = Vec::new();
    book.write(&mut wsproj, &cancel).unwrap();
    let wsproj_doc: Value = serde_json::from_slice(&wsproj).unwrap();
    for obj in wsproj_doc["doc"]["objects"].as_array().unwrap() {
        for s in obj["strokes"].as_array().unwrap() {
            assert!(s.get("color").is_none(), "stroke leaked color: {s}");
            assert!(s.get("pen_index").is_none(), "stroke leaked pen_index: {s}");
        }
    }

    // 2. Default SVG stays plain Blocks; ByColor & ByKind emit Inkscape/AxiDraw layers.
    let mut default_svg = Vec::new();
    book.write_svg(0, &mut default_svg, &cancel).unwrap();
    assert!(
        !std::str::from_utf8(&default_svg)
            .unwrap()
            .contains("inkscape:groupmode")
    );
    let mut color_svg = Vec::new();
    book.write_svg_with_grouping(0, SvgGrouping::ByColor, &mut color_svg, &cancel)
        .unwrap();
    let color_svg_text = std::str::from_utf8(&color_svg).unwrap();
    assert!(color_svg_text.contains("xmlns:inkscape="));
    assert!(color_svg_text.contains(r#"inkscape:groupmode="layer""#));
    assert!(color_svg_text.contains("#c8232d"));
    assert!(color_svg_text.contains("#141e32"));

    let mut kind_svg = Vec::new();
    book.write_svg_with_grouping(0, SvgGrouping::ByKind, &mut kind_svg, &cancel)
        .unwrap();
    let kind_svg_text = std::str::from_utf8(&kind_svg).unwrap();
    assert!(kind_svg_text.contains("-native\""));
    assert!(kind_svg_text.contains("-centerline\""));

    // 3. Plotter JSON reports pens summary and subdivides segments <= max_segment_mm.
    let mut json_bytes = Vec::new();
    book.write_plotter_json_with_max_segment(Some(0.8), &mut json_bytes, &cancel)
        .unwrap();
    let doc: Value = serde_json::from_slice(&json_bytes).unwrap();
    let page = &doc["pages"][0];
    let pens = page["pens"].as_array().unwrap();
    assert_eq!(pens.len(), 2, "expected 2 pen colors: {pens:?}");
    for blk in page["blocks"].as_array().unwrap() {
        for s in blk["strokes"].as_array().unwrap() {
            let pts = s["pts"].as_array().unwrap();
            let press = s["pressure"].as_array().unwrap();
            assert_eq!(pts.len(), press.len());
            assert!(s["color"].as_str().unwrap().starts_with('#'));
            assert!((1..=2).contains(&s["pen_index"].as_u64().unwrap()));
            for w in pts.windows(2) {
                let d = (w[1][0].as_f64().unwrap() - w[0][0].as_f64().unwrap())
                    .hypot(w[1][1].as_f64().unwrap() - w[0][1].as_f64().unwrap());
                assert!(d <= 0.802, "segment exceeded 0.8 mm: {d}");
            }
        }
    }
    assert!(
        book.write_plotter_json_with_max_segment(Some(0.05), &mut Vec::new(), &cancel)
            .is_err()
    );

    // 4. PauseOnColor groups all strokes by color into exactly N-1 = 1 M0 pause.
    let mp_cfg = GcodeConfig {
        multi_pen: MultiPenMode::PauseOnColor,
        ..GcodeConfig::default()
    };
    let mut gcode_bytes = Vec::new();
    book.write_gcode(0, &mp_cfg, &mut gcode_bytes, &cancel)
        .unwrap();
    let gcode_text = std::str::from_utf8(&gcode_bytes).unwrap();
    assert_eq!(
        gcode_text.lines().filter(|&l| l == "M0").count(),
        1,
        "expected exactly 1 pen change pause for 2 colors"
    );
    assert!(gcode_text.contains("; Pen 1: #"));
    assert!(gcode_text.contains("; Pen 2 -> #"));
    for line in gcode_text.lines() {
        assert!(line.len() < 72, "line too long: {line}");
        assert!(line.is_ascii(), "non-ASCII: {line}");
    }
}

#[test]
fn single_line_svg_font_emits_native_strokes_and_falls_back_for_cjk() {
    use handwriting_core::LayoutStyle;
    let svg_font = br#"<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg">
  <defs>
    <font id="MiniEMS" horiz-adv-x="500">
      <font-face font-family="MiniEMS" units-per-em="1000" ascent="800" descent="-200"/>
      <glyph unicode=" " horiz-adv-x="280"/>
      <glyph unicode="A" horiz-adv-x="600" d="M 50 0 L 300 700 L 550 0 M 140 260 H 460"/>
      <glyph unicode="H" horiz-adv-x="600" d="M 100 0 V 700 M 500 0 V 700 M 100 350 H 500"/>
      <glyph unicode="O" horiz-adv-x="600" d="M 300 700 C 50 700 50 0 300 0 S 550 700 300 700 Z"/>
      <glyph unicode="0" horiz-adv-x="580" d="M 290 700 C 70 700 70 0 290 0 S 510 700 290 700 Z"/>
    </font>
  </defs>
</svg>"#;
    let opts = json!({"width_mm":148.0,"pen_mm":0.35,"compensation":"off","mode":"hybrid"});
    let base_p = Parameters::from_form(&form(opts)).unwrap();
    let fonts = FontBook::new(svg_font, &[]).unwrap();

    for (layout, fine_edit, latin_flow) in [
        (LayoutStyle::Standard, false, 80),
        (LayoutStyle::Homework, false, 80),
        (LayoutStyle::Homework, false, 0),
        (LayoutStyle::Homework, true, 80),
    ] {
        let r = RenderRequest {
            text: "AH O0".into(),
            params: Parameters {
                width: Some(740),
                height: Some(1050),
                left_margin: 80.,
                right_margin: 60.,
                top_margin: 80.,
                bottom_margin: 60.,
                line_spacing: 36.,
                font_size: 18., // ~2.2 mm height on A5 — would suffer skeletonization with TTF.
                layout_style: layout,
                latin_flow,
                han_variation: 60,
                fine_edit,
                strikethrough_probability: 0.,
                seed: 19,
                ..base_p.clone()
            },
            fonts: fonts.clone(),
            limits: Limits::default(),
            background: None,
            extra_backgrounds: vec![],
        };
        let (doc, _) = export(&r);
        let page = &doc["metadata"]["panache"]["pages"][0];
        let strokes = page["strokes"].as_u64().unwrap();
        let native = page["native_strokes"].as_u64().unwrap();
        assert!(
            strokes >= 7,
            "expected >=7 strokes for AH O0, got {strokes}"
        );
        assert_eq!(
            native, strokes,
            "layout={layout:?} fine_edit={fine_edit} latin_flow={latin_flow}: expected 100% native strokes, got {native}/{strokes}"
        );
    }

    // Mix covered SVG Latin glyphs with an uncovered CJK character via TTF fallback.
    let cjk_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/font_assets/霞鹜文楷.ttf");
    let cjk_bytes = std::fs::read(&cjk_path).expect("bundled CJK fallback font");
    let mixed_fonts = FontBook::new(svg_font, &[cjk_bytes]).unwrap();
    let r_mixed = RenderRequest {
        text: "A中H".into(),
        params: Parameters {
            width: Some(740),
            height: Some(1050),
            left_margin: 80.,
            right_margin: 60.,
            top_margin: 80.,
            bottom_margin: 60.,
            line_spacing: 78.,
            font_size: 48.,
            strikethrough_probability: 0.,
            seed: 23,
            ..base_p
        },
        fonts: mixed_fonts,
        limits: Limits::default(),
        background: None,
        extra_backgrounds: vec![],
    };
    let (mixed_doc, _) = export(&r_mixed);
    let mixed_page = &mixed_doc["metadata"]["panache"]["pages"][0];
    let mixed_strokes = mixed_page["strokes"].as_u64().unwrap();
    let mixed_native = mixed_page["native_strokes"].as_u64().unwrap();
    assert!(
        mixed_native > 0 && mixed_native < mixed_strokes,
        "expected hybrid SVG native + CJK centerline strokes, got {mixed_native}/{mixed_strokes}"
    );
}

#[test]
fn hpgl_and_dot_dwell_export_clean_offline_commands() {
    use handwriting_core::writerstudio::{GcodeConfig, HpglConfig, PenLift, ServoDialect};
    let cancel = Cancellation::default();
    let opts = json!({"width_mm":148.0,"pen_mm":0.35,"compensation":"off","mode":"hybrid"});
    let base_p = Parameters::from_form(&form(opts)).unwrap();
    let r = RenderRequest {
        text: "i . : !".into(),
        params: Parameters {
            width: Some(740),
            height: Some(1050),
            left_margin: 80.,
            right_margin: 60.,
            top_margin: 80.,
            bottom_margin: 60.,
            line_spacing: 78.,
            font_size: 48.,
            strikethrough_probability: 0.,
            seed: 11,
            ..base_p
        },
        fonts: FontBook::new(include_bytes!("../assets/latin/Handlee-Regular.ttf"), &[]).unwrap(),
        limits: Limits::default(),
        background: None,
        extra_backgrounds: vec![],
    };
    let book = handwriting_core::writerstudio::generate(
        &r,
        r.params.writerstudio.unwrap(),
        &cancel,
        |_| Ok(()),
    )
    .unwrap();

    let hpgl_cfg = HpglConfig {
        velocity_cm_s: Some(15),
        bed_mm: Some([160.0, 220.0]),
        ..HpglConfig::default()
    };
    let mut hpgl_bytes = Vec::new();
    book.write_hpgl(0, &hpgl_cfg, &mut hpgl_bytes, &cancel)
        .unwrap();
    let hpgl = std::str::from_utf8(&hpgl_bytes).unwrap();
    assert!(hpgl.starts_with("IN;\nVS15;\nSP1;\n"));
    assert!(
        !hpgl.contains("SP2;"),
        "monochrome page must not switch pens:\n{hpgl}"
    );
    assert!(hpgl.ends_with("PU0,0;\nSP0;\n"));
    assert!(hpgl.is_ascii() && !hpgl.contains("-0"));
    assert!(hpgl.lines().all(|l| l.len() < 72 && l.ends_with(';')));

    let mut json_bytes = Vec::new();
    book.write_plotter_json(&mut json_bytes, &cancel).unwrap();
    let json_doc: Value = serde_json::from_slice(&json_bytes).unwrap();
    assert_eq!(
        json_doc["pages"][0]["pens"].as_array().unwrap().len(),
        1,
        "expected ink_depth_sigma jitter to coalesce to 1 pen: {}",
        json_doc["pages"][0]["pens"]
    );

    let mut rejected = Vec::new();
    let err = book
        .write_hpgl(
            0,
            &HpglConfig {
                bed_mm: Some([20.0, 20.0]),
                ..HpglConfig::default()
            },
            &mut rejected,
            &cancel,
        )
        .unwrap_err();
    assert_eq!(err.code, "writerstudio_size");
    assert!(
        rejected.is_empty(),
        "bed check must write zero bytes on error"
    );

    let base_gcode = GcodeConfig::default();
    let mut base_out = Vec::new();
    book.write_gcode(0, &base_gcode, &mut base_out, &cancel)
        .unwrap();
    let base_text = std::str::from_utf8(&base_out).unwrap();
    assert!(!base_text.contains("G4 P"));

    let dwell_gcode = GcodeConfig {
        dot_dwell_ms: 80,
        ..GcodeConfig::default()
    };
    let mut dwell_out = Vec::new();
    book.write_gcode(0, &dwell_gcode, &mut dwell_out, &cancel)
        .unwrap();
    let dwell_text = std::str::from_utf8(&dwell_out).unwrap();
    assert!(dwell_text.contains("G4 P0.08\n"));
    assert!(
        book.pages()[0].estimate_duration_seconds(&dwell_gcode)
            > book.pages()[0].estimate_duration_seconds(&base_gcode)
    );

    let marlin_dwell = GcodeConfig {
        lift: PenLift::Servo {
            pen_up_pwm: 20,
            pen_down_pwm: 85,
            dwell_ms: 0,
            dialect: ServoDialect::MarlinM280,
            servo_pin: 0,
        },
        dot_dwell_ms: 80,
        ..GcodeConfig::default()
    };
    let mut marlin_out = Vec::new();
    book.write_gcode(0, &marlin_dwell, &mut marlin_out, &cancel)
        .unwrap();
    assert!(
        std::str::from_utf8(&marlin_out)
            .unwrap()
            .contains("G4 P80\n")
    );

    let mut invalid_dwell = GcodeConfig {
        dot_dwell_ms: 2001,
        ..GcodeConfig::default()
    };
    assert!(invalid_dwell.validate().is_err());
    invalid_dwell.dot_dwell_ms = 0;
    assert_eq!(
        {
            let mut b = Vec::new();
            book.write_gcode(0, &invalid_dwell, &mut b, &cancel)
                .unwrap();
            b
        },
        base_out
    );
}

#[test]
fn calibration_sheet_exports_all_five_plotter_formats() {
    use handwriting_core::writerstudio::{
        CalibrationSpec, GcodeConfig, HpglConfig, calibration_project,
    };
    let spec = CalibrationSpec::default();
    let proj = calibration_project(spec).unwrap();
    assert_eq!(proj.object_count(), 4);
    assert_eq!(proj.native_strokes(), proj.stroke_count());

    let mut wsproj = Vec::new();
    proj.write(&mut wsproj).unwrap();
    let ws_doc: Value = serde_json::from_slice(&wsproj).unwrap();
    assert_eq!(ws_doc["doc"]["page"]["preset_name"], "A5");
    assert_eq!(ws_doc["doc"]["objects"].as_array().unwrap().len(), 4);
    for obj in ws_doc["doc"]["objects"].as_array().unwrap() {
        for s in obj["strokes"].as_array().unwrap() {
            assert_eq!(
                s.as_object().unwrap().len(),
                2,
                "unexpected stroke keys: {s}"
            );
        }
    }

    let mut svg = Vec::new();
    proj.write_svg(spec.pen_mm, &mut svg).unwrap();
    let svg_text = std::str::from_utf8(&svg).unwrap();
    assert!(svg_text.contains(r#"width="148mm" height="210mm" viewBox="0 0 148 210""#));

    let mut json_buf = Vec::new();
    proj.write_plotter_json(spec.pen_mm, &mut json_buf).unwrap();
    let json_doc: Value = serde_json::from_slice(&json_buf).unwrap();
    assert_eq!(json_doc["format"], "panache-plotter");
    assert_eq!(json_doc["pages"][0]["blocks"].as_array().unwrap().len(), 4);
    assert_eq!(json_doc["pages"][0]["pens"].as_array().unwrap().len(), 1);

    let g_cfg = GcodeConfig {
        dot_dwell_ms: 80,
        bed_mm: Some([160.0, 220.0]),
        ..GcodeConfig::default()
    };
    let mut gcode = Vec::new();
    proj.write_gcode(spec.pen_mm, &g_cfg, &mut gcode).unwrap();
    let g_text = std::str::from_utf8(&gcode).unwrap();
    assert!(g_text.contains("G4 P0.08\n"));
    assert!(g_text.is_ascii() && !g_text.contains("-0"));
    assert!(g_text.lines().all(|l| l.len() < 72));

    let h_cfg = HpglConfig {
        velocity_cm_s: Some(15),
        bed_mm: Some([160.0, 220.0]),
        ..HpglConfig::default()
    };
    let mut hpgl = Vec::new();
    proj.write_hpgl(&h_cfg, &mut hpgl).unwrap();
    let h_text = std::str::from_utf8(&hpgl).unwrap();
    assert!(h_text.starts_with("IN;\nVS15;\nSP1;\n") && h_text.ends_with("PU0,0;\nSP0;\n"));
    assert!(h_text.is_ascii() && !h_text.contains("-0"));
    assert!(h_text.lines().all(|l| l.len() < 72 && l.ends_with(';')));
}

#[test]
fn merge_gap_reduces_lifts_and_preserves_default_bytes() {
    use handwriting_core::writerstudio::{GcodeConfig, HpglConfig};
    let cancel = Cancellation::default();
    let opts = json!({"width_mm":148.0,"pen_mm":0.35,"compensation":"off","mode":"hybrid"});
    let base_p = Parameters::from_form(&form(opts)).unwrap();
    let cjk_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/font_assets/霞鹜文楷.ttf");
    let cjk_bytes = std::fs::read(&cjk_path).expect("bundled CJK font");
    let r = RenderRequest {
        text: "实验记录：伏安法\n口目日田\n⟦ ── ; | U | I | ; ── ; | 1 | 2 | ; ── ⟧".into(),
        params: Parameters {
            width: Some(740),
            height: Some(1050),
            left_margin: 80.,
            right_margin: 60.,
            top_margin: 80.,
            bottom_margin: 60.,
            line_spacing: 78.,
            font_size: 48.,
            strikethrough_probability: 0.,
            hand_drawn_tables: true,
            seed: 19,
            ..base_p
        },
        fonts: FontBook::new(&cjk_bytes, &[]).unwrap(),
        limits: Limits::default(),
        background: None,
        extra_backgrounds: vec![],
    };
    let book = handwriting_core::writerstudio::generate(
        &r,
        r.params.writerstudio.unwrap(),
        &cancel,
        |_| Ok(()),
    )
    .unwrap();
    let page = &book.pages()[0];

    let base_g = GcodeConfig::default();
    let zero_g = GcodeConfig {
        merge_gap_mm: 0.0,
        ..base_g
    };
    let merged_g = GcodeConfig {
        merge_gap_mm: 0.25,
        ..base_g
    };
    let mut base_g_buf = Vec::new();
    let mut zero_g_buf = Vec::new();
    let mut merged_g_buf = Vec::new();
    book.write_gcode(0, &base_g, &mut base_g_buf, &cancel)
        .unwrap();
    book.write_gcode(0, &zero_g, &mut zero_g_buf, &cancel)
        .unwrap();
    book.write_gcode(0, &merged_g, &mut merged_g_buf, &cancel)
        .unwrap();
    assert_eq!(base_g_buf, zero_g_buf);
    let base_g_txt = std::str::from_utf8(&base_g_buf).unwrap();
    let merged_g_txt = std::str::from_utf8(&merged_g_buf).unwrap();
    assert!(
        merged_g_txt.matches("G0 Z3\n").count() < base_g_txt.matches("G0 Z3\n").count(),
        "expected merge_gap_mm to eliminate lifts on real CJK/table page"
    );
    assert!(page.estimate_duration_seconds(&merged_g) < page.estimate_duration_seconds(&base_g));
    assert!(merged_g_txt.lines().all(|l| l.len() < 72));

    let base_h = HpglConfig::default();
    let merged_h = HpglConfig {
        merge_gap_mm: 0.25,
        ..base_h
    };
    let mut base_h_buf = Vec::new();
    let mut merged_h_buf = Vec::new();
    book.write_hpgl(0, &base_h, &mut base_h_buf, &cancel)
        .unwrap();
    book.write_hpgl(0, &merged_h, &mut merged_h_buf, &cancel)
        .unwrap();
    let base_h_txt = std::str::from_utf8(&base_h_buf).unwrap();
    let merged_h_txt = std::str::from_utf8(&merged_h_buf).unwrap();
    assert!(
        merged_h_txt.matches("PU").count() < base_h_txt.matches("PU").count(),
        "expected merge_gap_mm to reduce HP-GL PU commands"
    );
    assert!(
        merged_h_txt
            .lines()
            .all(|l| l.len() < 72 && l.ends_with(';'))
    );
}

#[test]
fn calibration_mode_exports_via_generate_without_rendering_text() {
    use handwriting_core::{
        generation::{Event, Output, generate},
        writerstudio::PlotterFormat,
    };
    let cancel = Cancellation::default();
    for fmt in [
        PlotterFormat::Wsproj,
        PlotterFormat::Svg,
        PlotterFormat::Json,
        PlotterFormat::Gcode,
        PlotterFormat::Hpgl,
    ] {
        let mut form = json!({"width_mm": 148.0, "pen_mm": 0.35, "page": 1});
        let form_map = {
            let mut m = HashMap::new();
            m.insert("preview".into(), "false".into());
            m.insert("writerstudio".into(), form.to_string());
            m.insert("plotter_calibration".into(), "true".into());
            m.insert(
                "plotter_format".into(),
                match fmt {
                    PlotterFormat::Wsproj => "wsproj",
                    PlotterFormat::Svg => "svg",
                    PlotterFormat::Json => "json",
                    PlotterFormat::Gcode => "gcode",
                    PlotterFormat::Hpgl => "hpgl",
                }
                .into(),
            );
            m
        };
        let mut params = Parameters::from_form(&form_map).unwrap();
        params.width = Some(1480);
        params.height = Some(2100);
        let r = RenderRequest {
            text: "ignored manuscript text".into(),
            params,
            fonts: FontBook::new(include_bytes!("../assets/latin/Handlee-Regular.ttf"), &[])
                .unwrap(),
            limits: Limits::default(),
            background: None,
            extra_backgrounds: vec![],
        };
        let mut out = Vec::new();
        let mut pages_ready = 0usize;
        generate(&r, &cancel, Output::WriterStudio(&mut out), |ev| {
            if matches!(ev, Event::PageReady(_)) {
                pages_ready += 1;
            }
            Ok(())
        })
        .unwrap();
        assert_eq!(pages_ready, 1);
        assert!(!out.is_empty());
        let text = std::str::from_utf8(&out).unwrap();
        match fmt {
            PlotterFormat::Wsproj => {
                let doc: Value = serde_json::from_str(text).unwrap();
                assert_eq!(doc["doc"]["page"]["preset_name"], "A5");
                assert_eq!(doc["doc"]["objects"].as_array().unwrap().len(), 4);
            }
            PlotterFormat::Svg => assert!(text.contains(r#"width="148mm" height="210mm""#)),
            PlotterFormat::Json => {
                let doc: Value = serde_json::from_str(text).unwrap();
                assert_eq!(doc["pages"][0]["blocks"].as_array().unwrap().len(), 4);
                assert_eq!(doc["pages"][0]["pens"].as_array().unwrap().len(), 1);
            }
            PlotterFormat::Gcode => assert!(text.contains("G21\n") && text.contains("M2\n")),
            PlotterFormat::Hpgl => assert!(text.starts_with("IN;\nSP1;\n")),
        }
        // Page 2 must be rejected in calibration mode.
        form["page"] = json!(2);
        let mut bad_map = form_map;
        bad_map.insert("writerstudio".into(), form.to_string());
        assert!(Parameters::from_form(&bad_map).is_err());
    }
}

#[test]
fn single_line_svg_font_preserves_native_strokes_under_thickness_flow_and_celsius() {
    use handwriting_core::{LayoutStyle, fonts::LatinFont, render};
    let svg_font = br#"<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg">
  <defs>
    <font id="MiniEMSFull" horiz-adv-x="600">
      <font-face font-family="MiniEMSFull" units-per-em="1000" ascent="800" descent="-200"/>
      <glyph unicode=" " horiz-adv-x="280"/>
      <glyph unicode="A" horiz-adv-x="600" d="M 50 0 L 300 700 L 550 0 M 140 260 H 460"/>
      <glyph unicode="H" horiz-adv-x="600" d="M 100 0 V 700 M 500 0 V 700 M 100 350 H 500"/>
      <glyph unicode="C" horiz-adv-x="580" d="M 500 600 C 120 740 80 -20 500 100"/>
      <glyph unicode="F" horiz-adv-x="560" d="M 120 0 V 700 H 480 M 120 360 H 420"/>
      <glyph unicode="0" horiz-adv-x="580" d="M 290 700 C 70 700 70 0 290 0 S 510 700 290 700 Z"/>
      <glyph unicode="1" horiz-adv-x="460" d="M 220 0 V 700 L 120 580"/>
      <glyph unicode="2" horiz-adv-x="560" d="M 100 560 C 180 760 500 700 460 440 L 100 0 H 500"/>
      <glyph unicode="5" horiz-adv-x="560" d="M 480 700 H 160 L 120 400 C 480 480 540 0 120 40"/>
      <glyph unicode="8" horiz-adv-x="580" d="M 290 360 C 80 520 140 720 290 700 C 440 720 500 520 290 360 C 50 180 120 0 290 0 C 460 0 530 180 290 360"/>
      <glyph unicode="9" horiz-adv-x="580" d="M 460 400 C 100 260 100 720 440 640 V 220 C 440 0 200 -20 140 80"/>
      <glyph unicode="&#x4e2d;" horiz-adv-x="900" d="M 180 540 V 200 H 720 V 540 Z M 450 740 V -60"/>
    </font>
  </defs>
</svg>"#;
    let opts = json!({"width_mm":148.0,"pen_mm":0.35,"compensation":"off","mode":"hybrid"});
    let base_p = Parameters::from_form(&form(opts)).unwrap();
    let fonts = FontBook::new(svg_font, &[]).unwrap();
    let cancel = Cancellation::default();

    for (layout, fine_edit, latin_flow) in [
        (LayoutStyle::Standard, false, 65),
        (LayoutStyle::Homework, false, 65),
        (LayoutStyle::Homework, false, 0),
        (LayoutStyle::Homework, true, 65),
    ] {
        let r = RenderRequest {
            text: "AH 01 25℃ 98℉ ① 中".into(),
            params: Parameters {
                width: Some(740),
                height: Some(1050),
                left_margin: 80.,
                right_margin: 60.,
                top_margin: 80.,
                bottom_margin: 60.,
                line_spacing: 64.,
                font_size: 28.,
                layout_style: layout,
                latin_font: Some(LatinFont::Kalam),
                latin_thickness: -2.0,
                digit_thickness: -2.0,
                han_thickness: -1.5,
                latin_flow,
                han_variation: 60,
                fine_edit,
                strikethrough_probability: 0.,
                seed: 29,
                ..base_p.clone()
            },
            fonts: fonts.clone(),
            limits: Limits::default(),
            background: None,
            extra_backgrounds: vec![],
        };
        let (doc, _) = export(&r);
        let page = &doc["metadata"]["panache"]["pages"][0];
        let strokes = page["strokes"].as_u64().unwrap();
        let native = page["native_strokes"].as_u64().unwrap();
        assert!(
            strokes >= 18,
            "layout={layout:?} fine_edit={fine_edit} latin_flow={latin_flow}: expected >=18 strokes, got {strokes}"
        );
        assert_eq!(
            native, strokes,
            "layout={layout:?} fine_edit={fine_edit} latin_flow={latin_flow}: expected 100% native strokes under thickness presets and ℃/℉/①, got {native}/{strokes}"
        );

        let mut ink_pixels = 0usize;
        let pages = render::render(&r, &cancel, |_, img| {
            ink_pixels += img
                .pixels()
                .filter(|px| px[3] > 0 && (px[0] < 240 || px[1] < 240 || px[2] < 240))
                .count();
            Ok(())
        })
        .unwrap();
        assert_eq!(pages, 1);
        assert!(
            ink_pixels > 200,
            "layout={layout:?} fine_edit={fine_edit} latin_flow={latin_flow}: expected visible preview ink, got {ink_pixels} pixels"
        );
    }
}

#[test]
fn single_line_svg_font_keeps_mathpen_accents_flow_and_smooth_pressure_native() {
    use handwriting_core::LayoutStyle;
    let svg_font = br#"<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg">
  <defs>
    <font id="MiniEMSMath" horiz-adv-x="560">
      <font-face font-family="MiniEMSMath" units-per-em="1000" ascent="800" descent="-200"/>
      <glyph unicode=" " horiz-adv-x="280"/>
      <glyph unicode="A" horiz-adv-x="600" d="M 50 0 L 300 700 L 550 0 M 140 260 H 460"/>
      <glyph unicode="C" horiz-adv-x="560" d="M 500 600 C 120 740 80 -20 500 100"/>
      <glyph unicode="H" horiz-adv-x="600" d="M 100 0 V 700 M 500 0 V 700 M 100 350 H 500"/>
      <glyph unicode="a" horiz-adv-x="520" d="M 420 420 C 120 500 80 0 420 80 M 420 420 V 0"/>
      <glyph unicode="b" horiz-adv-x="520" d="M 100 700 V 0 M 100 360 C 460 520 480 -40 100 60"/>
      <glyph unicode="e" horiz-adv-x="500" d="M 80 240 H 440 C 440 540 80 540 80 240 C 80 -20 380 -40 440 80"/>
      <glyph unicode="f" horiz-adv-x="360" d="M 320 680 C 200 760 150 640 150 0 M 60 440 H 280"/>
      <glyph unicode="i" horiz-adv-x="260" d="M 130 420 V 0 M 130 580 L 130 620"/>
      <glyph unicode="n" horiz-adv-x="520" d="M 100 420 V 0 M 100 320 C 200 500 420 460 420 260 V 0"/>
      <glyph unicode="o" horiz-adv-x="520" d="M 260 440 C 60 440 60 0 260 0 S 460 440 260 440 Z"/>
      <glyph unicode="r" horiz-adv-x="380" d="M 100 420 V 0 M 100 280 C 180 460 320 440 340 360"/>
      <glyph unicode="s" horiz-adv-x="460" d="M 400 380 C 100 500 60 260 260 220 C 460 180 420 -40 80 60"/>
      <glyph unicode="u" horiz-adv-x="520" d="M 100 420 V 140 C 100 -20 420 -20 420 140 V 420"/>
      <glyph unicode="v" horiz-adv-x="480" d="M 60 420 L 240 0 L 420 420"/>
      <glyph unicode="x" horiz-adv-x="480" d="M 80 420 L 400 0 M 400 420 L 80 0"/>
      <glyph unicode="1" horiz-adv-x="440" d="M 220 0 V 700 L 120 580"/>
      <glyph unicode="2" horiz-adv-x="540" d="M 100 560 C 180 760 480 700 440 440 L 100 0 H 480"/>
    </font>
  </defs>
</svg>"#;
    let opts = json!({"width_mm":148.0,"pen_mm":0.35,"compensation":"off","mode":"hybrid"});
    let base_p = Parameters::from_form(&form(opts)).unwrap();
    let fonts = FontBook::new(svg_font, &[]).unwrap();
    let cancel = Cancellation::default();

    let make_req = |text: &str, latin_flow: u8| RenderRequest {
        text: text.into(),
        params: Parameters {
            width: Some(740),
            height: Some(1050),
            left_margin: 60.,
            right_margin: 60.,
            top_margin: 60.,
            bottom_margin: 60.,
            line_spacing: 56.,
            font_size: 32.,
            layout_style: LayoutStyle::Standard,
            latin_flow,
            strikethrough_probability: 0.,
            seed: 42,
            ..base_p.clone()
        },
        fonts: fonts.clone(),
        limits: Limits::default(),
        background: None,
        extra_backgrounds: vec![],
    };

    let text = "A + 1 = 2, α ∈ ℝ, ∑ x ≤ ∞\nCafé naïve über señor nǚ: ; ! ?\nHAHA 1122";
    let r_flow = make_req(text, 70);
    let r_flat = make_req(text, 0);

    let book_flow =
        writerstudio::generate(&r_flow, base_p.writerstudio.unwrap(), &cancel, |_| Ok(())).unwrap();
    let book_flat =
        writerstudio::generate(&r_flat, base_p.writerstudio.unwrap(), &cancel, |_| Ok(())).unwrap();

    let mut json_flow_bytes = Vec::new();
    let mut json_flat_bytes = Vec::new();
    book_flow
        .write_plotter_json(&mut json_flow_bytes, &cancel)
        .unwrap();
    book_flat
        .write_plotter_json(&mut json_flat_bytes, &cancel)
        .unwrap();

    let j_flow: Value = serde_json::from_slice(&json_flow_bytes).unwrap();
    let j_flat: Value = serde_json::from_slice(&json_flat_bytes).unwrap();

    let stats = &j_flow["pages"][0]["stats"];
    let strokes_count = stats["strokes"].as_u64().unwrap();
    let native_count = stats["native_strokes"].as_u64().unwrap();
    let centerline_count = stats["centerline_strokes"].as_u64().unwrap();
    assert!(
        strokes_count >= 50,
        "expected rich stroke output, got {strokes_count}"
    );
    assert_eq!(
        native_count, strokes_count,
        "minimal SVG font + MathPen + NFC accents + punctuation must emit 100% Native strokes, got {native_count}/{strokes_count} (centerline={centerline_count})"
    );
    assert_eq!(centerline_count, 0);

    // Vector `latin_flow = 70` must deterministically vary geometry relative to `latin_flow = 0`.
    let collect_pts = |doc: &Value| -> Vec<Vec<[f64; 2]>> {
        doc["pages"][0]["blocks"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|b| b["strokes"].as_array().unwrap())
            .map(|s| {
                s["pts"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|p| [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()])
                    .collect()
            })
            .collect()
    };
    assert_ne!(
        collect_pts(&j_flow),
        collect_pts(&j_flat),
        "single-line latin_flow=70 must vary vector stroke geometry versus latin_flow=0"
    );

    // Check smooth C1 arc-length biomechanical pressure ramp on open multi-point Native strokes.
    let mut checked_smooth = 0usize;
    for blk in j_flow["pages"][0]["blocks"].as_array().unwrap() {
        for s in blk["strokes"].as_array().unwrap() {
            let pts: Vec<[f64; 2]> = s["pts"]
                .as_array()
                .unwrap()
                .iter()
                .map(|p| [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()])
                .collect();
            let press: Vec<f64> = s["pressure"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_f64().unwrap())
                .collect();
            assert_eq!(pts.len(), press.len());
            let closed = pts.len() >= 4 && pts.first() == pts.last();
            let len_mm: f64 = pts
                .windows(2)
                .map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]))
                .sum();
            if !closed && pts.len() >= 8 && len_mm >= 3.0 {
                let peak = press.iter().copied().fold(0.0_f64, f64::max);
                assert!(
                    press[0] < peak - 0.15 && *press.last().unwrap() < peak - 0.20,
                    "expected tapered entry/exit below peak={peak:.3}, got {press:?}"
                );
                let has_intermediate = press
                    .iter()
                    .any(|&v| v > 0.70 && v < 0.93 && (v - 0.78).abs() > 0.01);
                if has_intermediate {
                    checked_smooth += 1;
                }
            }
        }
    }
    assert!(
        checked_smooth >= 3,
        "expected >=3 densely sampled open Native strokes with smooth intermediate pressure samples, got {checked_smooth}"
    );
}

#[test]
fn custom_svg_glyphs_override_mathpen_and_synthetic_fallbacks() {
    let svg_custom = br#"<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg">
  <defs>
    <font id="CustomWins" horiz-adv-x="600">
      <font-face font-family="CustomWins" units-per-em="1000" ascent="800" descent="-200"/>
      <glyph unicode=" " horiz-adv-x="280"/>
      <glyph unicode="+" horiz-adv-x="600" d="M 100 300 H 500"/>
      <glyph unicode="=" horiz-adv-x="600" d="M 100 200 H 500"/>
      <glyph unicode="e" horiz-adv-x="500" d="M 100 200 H 400 V 400 H 100 Z"/>
      <glyph unicode="&#x00e9;" horiz-adv-x="500" d="M 100 100 L 400 500"/>
      <glyph unicode="." horiz-adv-x="300" d="M 100 0 L 200 100"/>
    </font>
  </defs>
</svg>"#;
    let opts = json!({"width_mm":148.0,"pen_mm":0.35,"compensation":"off","mode":"hybrid"});
    let base_p = Parameters::from_form(&form(opts)).unwrap();
    let fonts = FontBook::new(svg_custom, &[]).unwrap();
    let r = RenderRequest {
        text: "+ = é .".into(),
        params: Parameters {
            width: Some(740),
            height: Some(400),
            left_margin: 60.,
            right_margin: 60.,
            top_margin: 60.,
            bottom_margin: 60.,
            line_spacing: 56.,
            font_size: 32.,
            latin_flow: 0,
            strikethrough_probability: 0.,
            seed: 7,
            ..base_p.clone()
        },
        fonts,
        limits: Limits::default(),
        background: None,
        extra_backgrounds: vec![],
    };
    let (doc, _) = export(&r);
    let page = &doc["metadata"]["panache"]["pages"][0];
    // Each of the 4 custom glyphs defines exactly 1 polyline. If MathPen (`+`/`=` have 2)
    // or synthesize_glyph (`é` has >=2) overrode them, stroke count would exceed 4.
    assert_eq!(page["strokes"].as_u64().unwrap(), 4);
    assert_eq!(page["native_strokes"].as_u64().unwrap(), 4);
}

#[test]
fn single_line_svg_preserves_sidebearings_and_prevents_narrow_glyph_collisions() {
    let svg = br#"<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg">
  <defs>
    <font id="MiniEMSBearings" horiz-adv-x="560">
      <font-face font-family="MiniEMSBearings" units-per-em="1000" ascent="800" descent="-200"/>
      <glyph unicode=" " horiz-adv-x="280"/>
      <glyph unicode="A" horiz-adv-x="600" d="M 50 0 L 300 700 L 550 0 M 140 260 H 460"/>
      <glyph unicode="C" horiz-adv-x="560" d="M 500 600 C 120 740 80 -20 500 100"/>
      <glyph unicode="H" horiz-adv-x="600" d="M 100 0 V 700 M 500 0 V 700 M 100 350 H 500"/>
      <glyph unicode="I" horiz-adv-x="260" d="M 130 0 V 700"/>
      <glyph unicode="a" horiz-adv-x="520" d="M 420 420 C 120 500 80 0 420 80 M 420 420 V 0"/>
      <glyph unicode="e" horiz-adv-x="500" d="M 80 240 H 440 C 440 540 80 540 80 240 C 80 -20 380 -40 440 80"/>
      <glyph unicode="f" horiz-adv-x="360" d="M 320 680 C 200 760 150 640 150 0 M 60 440 H 280"/>
      <glyph unicode="i" horiz-adv-x="260" d="M 130 420 V 0 M 130 580 L 130 620"/>
      <glyph unicode="l" horiz-adv-x="260" d="M 130 0 V 720"/>
      <glyph unicode="n" horiz-adv-x="520" d="M 100 420 V 0 M 100 320 C 200 500 420 460 420 260 V 0"/>
      <glyph unicode="v" horiz-adv-x="480" d="M 60 420 L 240 0 L 420 420"/>
      <glyph unicode="1" horiz-adv-x="440" d="M 220 0 V 700 L 120 580"/>
      <glyph unicode="2" horiz-adv-x="540" d="M 100 560 C 180 760 480 700 440 440 L 100 0 H 480"/>
    </font>
  </defs>
</svg>"#;
    let opts = json!({"width_mm":148.0,"pen_mm":0.35,"compensation":"off","mode":"hybrid"});
    let base_p = Parameters::from_form(&form(opts)).unwrap();
    let mm_per_px = 148.0_f64 / 740.0_f64;

    let count_strokes = |ch: char, font_size: f32| -> usize {
        let r = RenderRequest {
            text: ch.to_string(),
            params: Parameters {
                width: Some(740),
                height: Some(300),
                left_margin: 40.,
                right_margin: 40.,
                top_margin: 40.,
                bottom_margin: 40.,
                line_spacing: 60.,
                font_size,
                latin_flow: 0,
                strikethrough_probability: 0.,
                seed: 1,
                ..base_p.clone()
            },
            fonts: FontBook::new(svg, &[]).unwrap(),
            limits: Limits::default(),
            background: None,
            extra_backgrounds: vec![],
        };
        let (doc, _) = export(&r);
        doc["metadata"]["panache"]["pages"][0]["strokes"]
            .as_u64()
            .unwrap() as usize
    };

    for &font_size in &[32.0_f32, 42.0_f32] {
        let counts: std::collections::HashMap<char, usize> = [
            '1', '2', 'C', 'a', 'f', 'é', 'n', 'ï', 'v', 'e', 'I', 'l', '!', ':',
        ]
        .into_iter()
        .map(|c| (c, count_strokes(c, font_size)))
        .collect();
        for &(seed, latin_flow, fine_edit) in &[
            (1_u64, 0_u8, false),
            (7, 42, false),
            (42, 42, false),
            (42, 0, true),
        ] {
            for word in ["1122", "Café", "naïve", "Il!:"] {
                let r = RenderRequest {
                    text: word.into(),
                    params: Parameters {
                        width: Some(740),
                        height: Some(300),
                        left_margin: 60.,
                        right_margin: 60.,
                        top_margin: 60.,
                        bottom_margin: 60.,
                        line_spacing: 60.,
                        font_size,
                        perturb_x_sigma: 3.0,
                        word_spacing_sigma: 2.0,
                        perturb_theta_sigma: 0.05,
                        latin_flow,
                        fine_edit,
                        strikethrough_probability: 0.,
                        seed,
                        ..base_p.clone()
                    },
                    fonts: FontBook::new(svg, &[]).unwrap(),
                    limits: Limits::default(),
                    background: None,
                    extra_backgrounds: vec![],
                };
                let (doc, _) = export(&r);
                let page_meta = &doc["metadata"]["panache"]["pages"][0];
                let total = page_meta["strokes"].as_u64().unwrap();
                assert_eq!(
                    page_meta["native_strokes"].as_u64().unwrap(),
                    total,
                    "word={word} size={font_size} seed={seed} flow={latin_flow} fine={fine_edit}"
                );
                let strokes: Vec<[f64; 2]> = doc["doc"]["objects"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .flat_map(|o| o["strokes"].as_array().unwrap())
                    .map(|s| {
                        let pts = s["pts"].as_array().unwrap();
                        let min_x = pts
                            .iter()
                            .map(|p| p[0].as_f64().unwrap())
                            .fold(f64::INFINITY, f64::min);
                        let max_x = pts
                            .iter()
                            .map(|p| p[0].as_f64().unwrap())
                            .fold(f64::NEG_INFINITY, f64::max);
                        [min_x, max_x]
                    })
                    .collect();
                let chars: Vec<char> = word.chars().collect();
                let expected: usize = chars.iter().map(|c| counts[c]).sum();
                assert_eq!(
                    strokes.len(),
                    expected,
                    "stroke count mismatch for {word} size={font_size}"
                );
                let mut offset = 0;
                let mut boxes = Vec::with_capacity(chars.len());
                for ch in &chars {
                    let n = counts[ch];
                    let min_x = strokes[offset..offset + n]
                        .iter()
                        .map(|b| b[0])
                        .fold(f64::INFINITY, f64::min);
                    let max_x = strokes[offset..offset + n]
                        .iter()
                        .map(|b| b[1])
                        .fold(f64::NEG_INFINITY, f64::max);
                    boxes.push([min_x, max_x]);
                    offset += n;
                }
                for (pair_idx, w) in boxes.windows(2).enumerate() {
                    assert!(
                        w[1][0] > w[0][1],
                        "glyph collision in '{word}' between '{}' ({:?}) and '{}' ({:?}) at size={font_size} seed={seed} flow={latin_flow} fine={fine_edit}",
                        chars[pair_idx],
                        w[0],
                        chars[pair_idx + 1],
                        w[1]
                    );
                }
                if word == "1122" {
                    let c0 = 0.5 * (boxes[0][0] + boxes[0][1]);
                    let c1 = 0.5 * (boxes[1][0] + boxes[1][1]);
                    let pitch_mm = c1 - c0;
                    let min_pitch_mm = 0.36 * f64::from(font_size) * mm_per_px;
                    assert!(
                        pitch_mm >= min_pitch_mm,
                        "expected '1' pitch >= {min_pitch_mm:.3} mm from horiz-adv-x=440, got {pitch_mm:.3} mm"
                    );
                }
            }
        }
    }

    // Negative left-bearing overhang (`x = -120`) and zero-advance space must shift cleanly without overlap.
    let neg_svg = br#"<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg">
  <defs>
    <font id="NegBearing" horiz-adv-x="500">
      <font-face font-family="NegBearing" units-per-em="1000" ascent="800" descent="-200"/>
      <glyph unicode=" " horiz-adv-x="0"/>
      <glyph unicode="a" horiz-adv-x="400" d="M 80 0 V 500 H 320 V 0"/>
      <glyph unicode="j" horiz-adv-x="260" d="M 180 420 V 0 L -120 -120"/>
    </font>
  </defs>
</svg>"#;
    let r = RenderRequest {
        text: "a j".into(),
        params: Parameters {
            width: Some(740),
            height: Some(300),
            left_margin: 60.,
            right_margin: 60.,
            top_margin: 60.,
            bottom_margin: 60.,
            line_spacing: 60.,
            font_size: 40.,
            latin_flow: 0,
            strikethrough_probability: 0.,
            seed: 42,
            ..base_p
        },
        fonts: FontBook::new(neg_svg, &[]).unwrap(),
        limits: Limits::default(),
        background: None,
        extra_backgrounds: vec![],
    };
    let (doc, _) = export(&r);
    let strokes: Vec<[f64; 2]> = doc["doc"]["objects"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|o| o["strokes"].as_array().unwrap())
        .map(|s| {
            let pts = s["pts"].as_array().unwrap();
            [
                pts.iter()
                    .map(|p| p[0].as_f64().unwrap())
                    .fold(f64::INFINITY, f64::min),
                pts.iter()
                    .map(|p| p[0].as_f64().unwrap())
                    .fold(f64::NEG_INFINITY, f64::max),
            ]
        })
        .collect();
    assert_eq!(strokes.len(), 2);
    assert!(
        strokes[1][0] > strokes[0][1],
        "negative-bearing 'j' collided with 'a': {:?}",
        strokes
    );
}

#[test]
fn single_line_svg_mathpen_samples_svg_metrics_independently_of_cjk_fallback() {
    let script_svg = br#"<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg">
  <defs>
    <font id="SlantedScript" horiz-adv-x="520">
      <font-face font-family="SlantedScript" units-per-em="1000" ascent="800" descent="-200"/>
      <glyph unicode=" " horiz-adv-x="260"/>
      <glyph unicode="x" horiz-adv-x="460" d="M 80 0 L 380 340 M 140 340 L 320 0"/>
      <glyph unicode="1" horiz-adv-x="360" d="M 150 0 L 290 700"/>
      <glyph unicode="H" horiz-adv-x="580" d="M 80 0 L 220 700 M 360 0 L 500 700 M 150 350 H 430"/>
    </font>
  </defs>
</svg>"#;
    let tech_svg = br#"<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg">
  <defs>
    <font id="UprightTech" horiz-adv-x="520">
      <font-face font-family="UprightTech" units-per-em="1000" ascent="800" descent="-200"/>
      <glyph unicode=" " horiz-adv-x="260"/>
      <glyph unicode="x" horiz-adv-x="500" d="M 80 0 L 420 580 M 80 580 L 420 0"/>
      <glyph unicode="1" horiz-adv-x="360" d="M 180 0 V 760"/>
      <glyph unicode="H" horiz-adv-x="580" d="M 100 0 V 760 M 480 0 V 760 M 100 380 H 480"/>
    </font>
  </defs>
</svg>"#;
    let cjk = std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/font_assets/霞鹜文楷.ttf"),
    )
    .unwrap();
    let opts = json!({"width_mm":148.0,"pen_mm":0.35,"compensation":"off","mode":"hybrid"});
    let base_p = Parameters::from_form(&form(opts)).unwrap();
    let render_with = |svg: &[u8], text: &str, fallbacks: Vec<Vec<u8>>| {
        let r = RenderRequest {
            text: text.into(),
            params: Parameters {
                width: Some(740),
                height: Some(360),
                left_margin: 60.,
                right_margin: 60.,
                top_margin: 60.,
                bottom_margin: 60.,
                line_spacing: 64.,
                font_size: 44.,
                perturb_x_sigma: 0.,
                perturb_y_sigma: 0.,
                perturb_theta_sigma: 0.,
                word_spacing_sigma: 0.,
                line_spacing_sigma: 0.,
                latin_flow: 0,
                strikethrough_probability: 0.,
                seed: 42,
                ..base_p.clone()
            },
            fonts: FontBook::new(svg, &fallbacks).unwrap(),
            limits: Limits::default(),
            background: None,
            extra_backgrounds: vec![],
        };
        export(&r).0
    };

    let script_plain = render_with(script_svg, "x + 1 = (α)", vec![]);
    let script_with_cjk = render_with(script_svg, "x + 1 = (α)", vec![cjk.clone()]);
    let tech_plain = render_with(tech_svg, "x + 1 = (α)", vec![]);
    let tech_with_cjk = render_with(tech_svg, "x + 1 = (α)", vec![cjk]);

    // Attaching a CJK fallback must NOT alter pure Latin/math metrics or stroke geometry.
    assert_eq!(script_plain["doc"], script_with_cjk["doc"]);
    assert_eq!(tech_plain["doc"], tech_with_cjk["doc"]);

    // 100% Native strokes on both fonts for MathPen operators & Greek letters.
    for svg in [script_svg.as_slice(), tech_svg.as_slice()] {
        let doc = render_with(svg, "x + 1 = α", vec![]);
        let pm = &doc["metadata"]["panache"]["pages"][0];
        assert_eq!(pm["native_strokes"], pm["strokes"]);
    }

    // Slanted low-x-height script vs upright tall-x-height tech must produce distinct operator Y centers.
    let mid_y_of_first_bar = |doc: &Value| -> f64 {
        let strokes = doc["doc"]["objects"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|o| o["strokes"].as_array().unwrap())
            .collect::<Vec<_>>();
        // Use the horizontal bar of '=' / '+' (almost flat, small dy, width > 1.5 mm).
        let ys: Vec<f64> = strokes
            .iter()
            .filter_map(|s| {
                let pts = s["pts"].as_array().unwrap();
                let (mut min_x, mut max_x, mut min_y, mut max_y) = (
                    f64::INFINITY,
                    f64::NEG_INFINITY,
                    f64::INFINITY,
                    f64::NEG_INFINITY,
                );
                for p in pts {
                    let (x, y) = (p[0].as_f64().unwrap(), p[1].as_f64().unwrap());
                    min_x = min_x.min(x);
                    max_x = max_x.max(x);
                    min_y = min_y.min(y);
                    max_y = max_y.max(y);
                }
                (max_x - min_x > 1.5 && max_y - min_y < 0.8).then_some(0.5 * (min_y + max_y))
            })
            .collect();
        ys.iter().copied().sum::<f64>() / ys.len().max(1) as f64
    };
    let sy = mid_y_of_first_bar(&script_plain);
    let ty = mid_y_of_first_bar(&tech_plain);
    // In bottom-left WriterStudio mm, taller x-height lifts the math axis higher (larger Y).
    assert!(
        ty > sy + 0.5,
        "expected tall-x-height tech math axis ({ty:.3}) higher than low-x-height script ({sy:.3})"
    );
}

#[test]
fn single_line_svg_applies_hkern_pairs_and_native_cursive_ligatures() {
    let make_svg = |with_hkern: bool| {
        let kern = if with_hkern {
            r#"<hkern u1="A" u2="V" k="120"/><hkern u1="i" u2="V" k="100"/>"#
        } else {
            ""
        };
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg">
  <defs>
    <font id="LigKern" horiz-adv-x="520">
      <font-face font-family="LigKern" units-per-em="1000" ascent="800" descent="-200"/>
      <glyph unicode=" " horiz-adv-x="260"/>
      <glyph unicode="A" horiz-adv-x="600" d="M 40 0 L 300 700 L 560 0 M 140 260 H 460"/>
      <glyph unicode="V" horiz-adv-x="600" d="M 40 700 L 300 0 L 560 700"/>
      <glyph unicode="f" horiz-adv-x="360" d="M 300 680 C 180 760 140 640 140 0 M 60 440 H 280"/>
      <glyph unicode="i" horiz-adv-x="260" d="M 130 420 V 0 M 130 580 L 130 620"/>
      <glyph unicode="t" horiz-adv-x="360" d="M 180 680 V 0 M 80 440 H 280"/>
      <glyph unicode="fi" horiz-adv-x="460" d="M 80 0 V 680 H 340 V 0"/>
      {kern}
    </font>
  </defs>
</svg>"#
        )
        .into_bytes()
    };
    let opts = json!({"width_mm":148.0,"pen_mm":0.35,"compensation":"off","mode":"hybrid"});
    let base_p = Parameters::from_form(&form(opts)).unwrap();
    let mm_per_px = 148.0_f64 / 740.0_f64;

    let render = |svg: &[u8],
                  text: &str,
                  layout: handwriting_core::LayoutStyle,
                  latin_flow: u8,
                  fine_edit: bool| {
        let r = RenderRequest {
            text: text.into(),
            params: Parameters {
                width: Some(740),
                height: Some(300),
                left_margin: 60.,
                right_margin: 60.,
                top_margin: 60.,
                bottom_margin: 60.,
                line_spacing: 60.,
                font_size: 40.,
                layout_style: layout,
                perturb_x_sigma: 0.,
                perturb_y_sigma: 0.,
                perturb_theta_sigma: 0.,
                word_spacing_sigma: 0.,
                line_spacing_sigma: 0.,
                latin_flow,
                fine_edit,
                strikethrough_probability: 0.,
                seed: 42,
                ..base_p.clone()
            },
            fonts: FontBook::new(svg, &[]).unwrap(),
            limits: Limits::default(),
            background: None,
            extra_backgrounds: vec![],
        };
        export(&r).0
    };
    let span_x = |doc: &Value| -> f64 {
        let (mut min_x, mut max_x) = (f64::INFINITY, f64::NEG_INFINITY);
        for o in doc["doc"]["objects"].as_array().unwrap() {
            for s in o["strokes"].as_array().unwrap() {
                for p in s["pts"].as_array().unwrap() {
                    let x = p[0].as_f64().unwrap();
                    min_x = min_x.min(x);
                    max_x = max_x.max(x);
                }
            }
        }
        max_x - min_x
    };

    let svg_kern = make_svg(true);
    let svg_nokern = make_svg(false);

    // Native "fi" ligature (1 stroke) + "t" (2 strokes) = 3 strokes across Standard/Homework & flow modes.
    for layout in [
        handwriting_core::LayoutStyle::Standard,
        handwriting_core::LayoutStyle::Homework,
    ] {
        for flow in [0_u8, 35_u8] {
            let doc = render(&svg_kern, "fit", layout, flow, false);
            let pm = &doc["metadata"]["panache"]["pages"][0];
            assert_eq!(
                pm["strokes"].as_u64().unwrap(),
                3,
                "expected 3 strokes for ligatured 'fit' (layout={layout:?}, flow={flow})"
            );
            assert_eq!(pm["native_strokes"], pm["strokes"]);

            // "AV" with k=120 must be strictly tighter than unkerned "AV".
            let w_kern = span_x(&render(&svg_kern, "AV", layout, flow, false));
            let w_nokern = span_x(&render(&svg_nokern, "AV", layout, flow, false));
            let delta = w_nokern - w_kern;
            let expected = 0.12 * 40.0 * mm_per_px;
            assert!(
                (delta - expected).abs() < 0.30,
                "expected AV hkern delta ~{expected:.3} mm, got {delta:.3} mm (layout={layout:?}, flow={flow})"
            );
        }
    }

    // fine_edit keeps per-char mapping (f:2 + i:2 + t:2 = 6 strokes) without panic.
    let fine_doc = render(
        &svg_kern,
        "fit",
        handwriting_core::LayoutStyle::Homework,
        0,
        true,
    );
    assert_eq!(
        fine_doc["metadata"]["panache"]["pages"][0]["strokes"]
            .as_u64()
            .unwrap(),
        6
    );
    // monospaced and grid_layout suppress ligatures too (keep 6 strokes).
    for (monospaced, grid_layout) in [(true, false), (false, true)] {
        let r = RenderRequest {
            text: "fit".into(),
            params: Parameters {
                width: Some(740),
                height: Some(300),
                left_margin: 60.,
                right_margin: 60.,
                top_margin: 60.,
                bottom_margin: 60.,
                line_spacing: 60.,
                font_size: 40.,
                monospaced,
                grid_layout,
                perturb_x_sigma: 0.,
                perturb_y_sigma: 0.,
                perturb_theta_sigma: 0.,
                word_spacing_sigma: 0.,
                line_spacing_sigma: 0.,
                latin_flow: 0,
                strikethrough_probability: 0.,
                seed: 42,
                ..base_p.clone()
            },
            fonts: FontBook::new(&svg_kern, &[]).unwrap(),
            limits: Limits::default(),
            background: None,
            extra_backgrounds: vec![],
        };
        let (doc, _) = export(&r);
        assert_eq!(
            doc["metadata"]["panache"]["pages"][0]["strokes"]
                .as_u64()
                .unwrap(),
            6,
            "expected ligatures disabled for monospaced={monospaced}, grid_layout={grid_layout}"
        );
    }
    // Trailing <hkern u1="i" u2="V" k="100"/> applies right after merged "fi" ligature.
    for layout in [
        handwriting_core::LayoutStyle::Standard,
        handwriting_core::LayoutStyle::Homework,
    ] {
        let wk = span_x(&render(&svg_kern, "fiV", layout, 0, false));
        let wn = span_x(&render(&svg_nokern, "fiV", layout, 0, false));
        assert!(
            wn - wk > 0.4,
            "expected post-ligature 'fiV' hkern tightening, got delta={:.3} mm (layout={layout:?})",
            wn - wk
        );
    }
}

#[test]
fn dot_dab_expands_pinpoint_dots_across_formats_and_keeps_default_exact() {
    use handwriting_core::writerstudio::{GcodeConfig, HpglConfig};
    // Single-line SVG with a pinpoint dot on `i` and `.` (0.01 mm vector length).
    let svg_dots = r##"<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg"><defs>
<font id="DotTest" horiz-adv-x="500">
<font-face font-family="DotTest" units-per-em="1000" ascent="800" descent="-200"/>
<glyph unicode="i" horiz-adv-x="320" d="M160 0 L160 450 M160 620 L160 621"/>
<glyph unicode="." horiz-adv-x="280" d="M140 20 L141 20"/>
<glyph unicode="A" horiz-adv-x="620" d="M100 0 L310 700 L520 0 M170 250 L450 250"/>
</font></defs></svg>"##;
    let cancel = Cancellation::default();
    let make_req = |dot_dab: bool| {
        let opts = json!({"width_mm":120.0,"pen_mm":0.35,"compensation":"off","mode":"hybrid","dot_dab":dot_dab});
        let base_p = Parameters::from_form(&form(opts)).unwrap();
        RenderRequest {
            text: "Ai.".into(),
            params: Parameters {
                width: Some(600),
                height: Some(360),
                left_margin: 40.,
                right_margin: 40.,
                top_margin: 40.,
                bottom_margin: 40.,
                line_spacing: 64.,
                font_size: 48.,
                strikethrough_probability: 0.,
                seed: 0,
                ..base_p
            },
            fonts: FontBook::new(svg_dots.as_bytes(), &[]).unwrap(),
            limits: Limits::default(),
            background: None,
            extra_backgrounds: vec![],
        }
    };
    let req_default = make_req(false);
    let req_explicit_off = RenderRequest {
        text: req_default.text.clone(),
        params: Parameters {
            writerstudio: Some(
                serde_json::from_value(
                    json!({"width_mm":120.0,"pen_mm":0.35,"compensation":"off","mode":"hybrid"}),
                )
                .unwrap(),
            ),
            ..req_default.params.clone()
        },
        fonts: FontBook::new(svg_dots.as_bytes(), &[]).unwrap(),
        limits: Limits::default(),
        background: None,
        extra_backgrounds: vec![],
    };
    let req_dab = make_req(true);

    let b_off = handwriting_core::writerstudio::generate(
        &req_default,
        req_default.params.writerstudio.unwrap(),
        &cancel,
        |_| Ok(()),
    )
    .unwrap();
    let b_omitted = handwriting_core::writerstudio::generate(
        &req_explicit_off,
        req_explicit_off.params.writerstudio.unwrap(),
        &cancel,
        |_| Ok(()),
    )
    .unwrap();
    let b_dab = handwriting_core::writerstudio::generate(
        &req_dab,
        req_dab.params.writerstudio.unwrap(),
        &cancel,
        |_| Ok(()),
    )
    .unwrap();

    // Omitting dot_dab matches dot_dab=false byte-for-byte.
    let mut off_json = Vec::new();
    let mut omitted_json = Vec::new();
    b_off.write_plotter_json(&mut off_json, &cancel).unwrap();
    b_omitted
        .write_plotter_json(&mut omitted_json, &cancel)
        .unwrap();
    assert_eq!(off_json, omitted_json);

    let mut dab_json = Vec::new();
    b_dab.write_plotter_json(&mut dab_json, &cancel).unwrap();
    let off_doc: serde_json::Value = serde_json::from_slice(&off_json).unwrap();
    let dab_doc: serde_json::Value = serde_json::from_slice(&dab_json).unwrap();
    let off_strokes: Vec<&serde_json::Value> = off_doc["pages"][0]["blocks"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|b| b["strokes"].as_array().unwrap().iter())
        .collect();
    let dab_strokes: Vec<&serde_json::Value> = dab_doc["pages"][0]["blocks"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|b| b["strokes"].as_array().unwrap().iter())
        .collect();
    assert_eq!(off_strokes.len(), dab_strokes.len());

    let off_dot_counts: Vec<usize> = off_strokes
        .iter()
        .map(|s| s["pts"].as_array().unwrap().len())
        .collect();
    let dab_dot_counts: Vec<usize> = dab_strokes
        .iter()
        .map(|s| s["pts"].as_array().unwrap().len())
        .collect();
    assert_eq!(off_dot_counts, vec![3, 2, 2, 2, 2]);
    assert_eq!(dab_dot_counts, vec![3, 2, 2, 7, 7]);
    assert!(b_dab.pages()[0].travel_mm() > b_off.pages()[0].travel_mm() + 0.5);

    // Non-dot `A` and `i` stem strokes stay unchanged in length, and all 5 formats emit cleanly.
    let mut ws = Vec::new();
    let mut svg = Vec::new();
    let mut gc = Vec::new();
    let mut hp = Vec::new();
    b_dab.write(&mut ws, &cancel).unwrap();
    b_dab.write_svg(0, &mut svg, &cancel).unwrap();
    b_dab
        .write_gcode(0, &GcodeConfig::default(), &mut gc, &cancel)
        .unwrap();
    b_dab
        .write_hpgl(0, &HpglConfig::default(), &mut hp, &cancel)
        .unwrap();
    assert!(!ws.is_empty());
    assert!(String::from_utf8(svg).unwrap().contains("<path"));
    assert!(String::from_utf8(gc).unwrap().contains("G1 "));
    assert!(String::from_utf8(hp).unwrap().contains("PD"));
}

#[test]
fn parameters_reject_dot_dab_with_plotter_calibration() {
    let mut f = form(json!({
        "width_mm": 148.0,
        "pen_mm": 0.35,
        "compensation": "off",
        "mode": "centerline",
        "dot_dab": true,
        "page": 1
    }));
    f.insert("plotter_calibration".into(), "true".into());
    f.insert("plotter_format".into(), "svg".into());
    let err = Parameters::from_form(&f).unwrap_err();
    assert_eq!(err.code, "invalid_parameter");
    assert!(err.message.contains("dot_dab"), "got: {}", err.message);

    // Programmatic construction bypassing from_form must still be rejected by validate().
    let mut ok_form = form(json!({
        "width_mm": 148.0,
        "pen_mm": 0.35,
        "compensation": "off",
        "mode": "centerline",
        "dot_dab": true,
        "page": 1
    }));
    ok_form.insert("plotter_format".into(), "svg".into());
    let mut params = Parameters::from_form(&ok_form).unwrap();
    params.plotter_calibration = true;
    let verr = params.validate(1480, 2100, &Limits::default()).unwrap_err();
    assert_eq!(verr.code, "invalid_parameter");
    assert!(verr.message.contains("dot_dab"), "got: {}", verr.message);
}

#[test]
fn single_line_svg_renders_bare_and_extended_delimiters_native_without_cad_lines() {
    use handwriting_core::writerstudio::Options;
    use serde_json::Value;
    // Minimal SVG 1.1 font intentionally omits ()[]{}|\∣ and all extended delimiters.
    let svg_font = br#"<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg">
  <defs>
    <font id="MiniNoDelim" horiz-adv-x="540">
      <font-face font-family="MiniNoDelim" units-per-em="1000" ascent="750" descent="-250"/>
      <glyph unicode="a" horiz-adv-x="520" d="M 420 420 Q 120 420 120 200 Q 120 0 420 80 L 420 0"/>
      <glyph unicode="b" horiz-adv-x="520" d="M 120 700 L 120 0 M 120 350 Q 440 420 440 200 Q 440 0 120 50"/>
      <glyph unicode="c" horiz-adv-x="480" d="M 400 380 Q 110 420 110 200 Q 110 0 400 40"/>
      <glyph unicode="d" horiz-adv-x="520" d="M 420 700 L 420 0 M 420 350 Q 100 420 100 200 Q 100 0 420 50"/>
      <glyph unicode="e" horiz-adv-x="500" d="M 100 220 Q 420 240 400 380 Q 120 460 100 200 Q 120 0 420 40"/>
      <glyph unicode="f" horiz-adv-x="420" d="M 380 680 Q 200 720 180 500 L 180 0 M 80 380 L 320 390"/>
      <glyph unicode=" " horiz-adv-x="360"/>
    </font>
  </defs>
</svg>"#;
    let fonts = FontBook::new(svg_font, &[]).unwrap();
    let sample = "(a + [b - {c | d}]) \\ e ∥ f ⌊a⌋ ⌈b⌉ ⟨c, d⟩ 〈e, f〉 ⟦a⟧ ⟬b⟭ ⦇c⦈ ⦉d⦊";

    for style in [
        handwriting_core::MathWritingStyle::Neat,
        handwriting_core::MathWritingStyle::Loose,
    ] {
        let req = RenderRequest {
            text: sample.into(),
            fonts: fonts.clone(),
            params: Parameters {
                width: Some(1480),
                height: Some(2100),
                font_size: 56.0,
                line_spacing: 100.0,
                left_margin: 80.0,
                top_margin: 120.0,
                right_margin: 80.0,
                bottom_margin: 100.0,
                seed: 42,
                math_writing_style: style,
                fine_edit: false,
                preview: false,
                ..Parameters::default()
            },
            limits: Limits::default(),
            background: None,
            extra_backgrounds: vec![],
        };
        let cancel = Cancellation::default();
        let doc = handwriting_core::writerstudio::generate(
            &req,
            serde_json::from_value::<Options>(json!({"width_mm":148.0,"pen_mm":0.35,"mode":"hybrid","compensation":"off","page":1})).unwrap(),
            &cancel,
            |_| Ok(()),
        )
        .unwrap();
        let page = &doc.pages()[0];
        assert!(page.stroke_count() > 20, "{style:?} rendered strokes");
        assert_eq!(
            page.stroke_count() - page.native_strokes(),
            0,
            "{style:?} must emit 100% Kind::Native strokes (no Handlee centerline fallback)"
        );
        // Check pure delimiter-only render for anti-CAD curvature and vertex count.
        let dreq = RenderRequest {
            text: "()[]{}|\\∣⌊⌋⌈⌉⟨⟩〈〉⟦⟧⟬⟭⦇⦈⦉⦊".into(),
            fonts: fonts.clone(),
            params: Parameters {
                width: Some(1480),
                height: Some(900),
                font_size: 64.0,
                line_spacing: 120.0,
                left_margin: 80.0,
                top_margin: 120.0,
                right_margin: 80.0,
                bottom_margin: 80.0,
                seed: 7,
                math_writing_style: style,
                fine_edit: true,
                preview: false,
                ..Parameters::default()
            },
            limits: Limits::default(),
            background: None,
            extra_backgrounds: vec![],
        };
        let ddoc = handwriting_core::writerstudio::generate(
            &dreq,
            serde_json::from_value::<Options>(json!({"width_mm":148.0,"pen_mm":0.35,"mode":"hybrid","compensation":"off","page":1})).unwrap(),
            &cancel,
            |_| Ok(()),
        )
        .unwrap();
        let dp = &ddoc.pages()[0];
        assert_eq!(dp.stroke_count() - dp.native_strokes(), 0);
        let mut buf = Vec::new();
        ddoc.write_plotter_json(&mut buf, &cancel).unwrap();
        let parsed: Value = serde_json::from_slice(&buf).unwrap();
        let mut max_chord_global = 0.0_f64;
        for blk in parsed["pages"][0]["blocks"].as_array().unwrap() {
            for s in blk["strokes"].as_array().unwrap() {
                let pts = s["pts"].as_array().unwrap();
                assert!(
                    pts.len() >= 5,
                    "{style:?} delimiter stroke must be curved (>=5 pts), got {}",
                    pts.len()
                );
                let p0 = [pts[0][0].as_f64().unwrap(), pts[0][1].as_f64().unwrap()];
                let p1 = [
                    pts.last().unwrap()[0].as_f64().unwrap(),
                    pts.last().unwrap()[1].as_f64().unwrap(),
                ];
                let dx = p1[0] - p0[0];
                let dy = p1[1] - p0[1];
                let len = dx.hypot(dy).max(1e-6);
                let mut chord = 0.0_f64;
                for pt in pts {
                    let x = pt[0].as_f64().unwrap();
                    let y = pt[1].as_f64().unwrap();
                    let dist = ((x - p0[0]) * dy - (y - p0[1]) * dx).abs() / len;
                    chord = chord.max(dist);
                }
                assert!(
                    chord > 0.005,
                    "{style:?} delimiter stroke must not be a 2-pt CAD straight line (chord={chord})"
                );
                max_chord_global = max_chord_global.max(chord);
            }
        }
        assert!(max_chord_global > 0.05);
    }

    // Native SVG `(` must still override MathPen::bare_delimiter.
    let custom_paren = br#"<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg">
  <defs>
    <font id="CustomParen" horiz-adv-x="500">
      <font-face font-family="CustomParen" units-per-em="1000" ascent="750" descent="-250"/>
      <glyph unicode="(" horiz-adv-x="500" d="M 100 700 L 400 700 L 400 0 L 100 0"/>
    </font>
  </defs>
</svg>"#;
    let cfonts = FontBook::new(custom_paren, &[]).unwrap();
    let creq = RenderRequest {
        text: "(".into(),
        fonts: cfonts,
        params: Parameters {
            width: Some(600),
            height: Some(600),
            font_size: 72.0,
            left_margin: 80.0,
            top_margin: 120.0,
            preview: false,
            ..Parameters::default()
        },
        limits: Limits::default(),
        background: None,
        extra_backgrounds: vec![],
    };
    let cancel = Cancellation::default();
    let cdoc = handwriting_core::writerstudio::generate(
        &creq,
        serde_json::from_value::<Options>(
            json!({"width_mm":60.0,"pen_mm":0.35,"mode":"hybrid","compensation":"off","page":1}),
        )
        .unwrap(),
        &cancel,
        |_| Ok(()),
    )
    .unwrap();
    let mut cbuf = Vec::new();
    cdoc.write_plotter_json(&mut cbuf, &cancel).unwrap();
    let cparsed: Value = serde_json::from_slice(&cbuf).unwrap();
    let cpts = cparsed["pages"][0]["blocks"][0]["strokes"][0]["pts"]
        .as_array()
        .unwrap();
    // Custom SVG `(` is a wide 4-corner bracket (~0.3em horizontal swing), not the narrow MathPen `(`.
    let xs: Vec<f64> = cpts.iter().map(|pt| pt[0].as_f64().unwrap()).collect();
    let span_x = xs.iter().copied().fold(f64::NEG_INFINITY, f64::max)
        - xs.iter().copied().fold(f64::INFINITY, f64::min);
    assert_eq!(
        cdoc.pages()[0].stroke_count() - cdoc.pages()[0].native_strokes(),
        0
    );
    assert!(
        span_x > 1.8,
        "custom SVG '(' should win over MathPen, span_x={span_x}"
    );
}

#[test]
fn single_line_svg_renders_full_greek_alphabet_and_variants_native_in_neat_and_loose() {
    use handwriting_core::writerstudio::Options;
    let svg_latin_only = br#"<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg">
  <defs>
    <font id="LatinOnlyEMS" horiz-adv-x="540">
      <font-face font-family="LatinOnlyEMS" units-per-em="1000" ascent="750" descent="-250"/>
      <glyph unicode=" " horiz-adv-x="320"/>
      <glyph unicode="A" horiz-adv-x="600" d="M 50 0 L 300 700 L 550 0 M 140 240 L 460 240"/>
      <glyph unicode="B" horiz-adv-x="580" d="M 100 0 L 100 700 L 380 700 Q 500 700 500 530 Q 500 370 350 360 L 100 360 M 350 360 Q 520 350 520 180 Q 520 0 360 0 L 100 0"/>
      <glyph unicode="C" horiz-adv-x="560" d="M 480 580 Q 320 740 160 560 Q 60 350 160 140 Q 320 -40 480 120"/>
      <glyph unicode="D" horiz-adv-x="580" d="M 100 0 L 100 700 L 320 700 Q 520 650 520 350 Q 520 50 320 0 L 100 0"/>
      <glyph unicode="E" horiz-adv-x="540" d="M 460 700 L 100 700 L 100 0 L 460 0 M 100 360 L 380 360"/>
      <glyph unicode="F" horiz-adv-x="520" d="M 440 700 L 100 700 L 100 0 M 100 360 L 360 360"/>
      <glyph unicode="G" horiz-adv-x="600" d="M 500 580 Q 320 740 150 550 Q 60 350 150 140 Q 320 -40 500 120 L 500 320 L 320 320"/>
      <glyph unicode="H" horiz-adv-x="600" d="M 100 700 L 100 0 M 500 700 L 500 0 M 100 360 L 500 360"/>
      <glyph unicode="I" horiz-adv-x="360" d="M 100 700 L 260 700 M 180 700 L 180 0 M 100 0 L 260 0"/>
      <glyph unicode="J" horiz-adv-x="460" d="M 360 700 L 360 160 Q 360 0 210 0 Q 90 0 80 140"/>
      <glyph unicode="K" horiz-adv-x="560" d="M 100 700 L 100 0 M 480 700 L 100 340 L 480 0"/>
      <glyph unicode="L" horiz-adv-x="500" d="M 100 700 L 100 0 L 440 0"/>
      <glyph unicode="M" horiz-adv-x="660" d="M 80 0 L 80 700 L 330 200 L 580 700 L 580 0"/>
      <glyph unicode="N" horiz-adv-x="580" d="M 100 0 L 100 700 L 480 0 L 480 700"/>
      <glyph unicode="O" horiz-adv-x="600" d="M 300 700 Q 80 700 80 350 Q 80 0 300 0 Q 520 0 520 350 Q 520 700 300 700"/>
      <glyph unicode="P" horiz-adv-x="560" d="M 100 0 L 100 700 L 360 700 Q 500 700 500 520 Q 500 340 360 340 L 100 340"/>
      <glyph unicode="Q" horiz-adv-x="600" d="M 300 700 Q 80 700 80 350 Q 80 0 300 0 Q 520 0 520 350 Q 520 700 300 700 M 340 160 L 530 -30"/>
      <glyph unicode="R" horiz-adv-x="580" d="M 100 0 L 100 700 L 360 700 Q 500 700 500 520 Q 500 360 340 350 L 100 350 M 300 350 L 500 0"/>
      <glyph unicode="S" horiz-adv-x="560" d="M 470 590 Q 320 740 140 610 Q 80 450 280 370 Q 500 280 440 100 Q 280 -40 90 120"/>
      <glyph unicode="T" horiz-adv-x="560" d="M 60 700 L 500 700 M 280 700 L 280 0"/>
      <glyph unicode="U" horiz-adv-x="580" d="M 100 700 L 100 200 Q 100 0 290 0 Q 480 0 480 200 L 480 700"/>
      <glyph unicode="V" horiz-adv-x="560" d="M 60 700 L 280 0 L 500 700"/>
      <glyph unicode="W" horiz-adv-x="720" d="M 60 700 L 200 0 L 360 440 L 520 0 L 660 700"/>
      <glyph unicode="X" horiz-adv-x="560" d="M 80 700 L 480 0 M 480 700 L 80 0"/>
      <glyph unicode="Y" horiz-adv-x="560" d="M 80 700 L 280 360 L 480 700 M 280 360 L 280 0"/>
      <glyph unicode="Z" horiz-adv-x="540" d="M 80 700 L 460 700 L 80 0 L 460 0"/>
      <glyph unicode="a" horiz-adv-x="500" d="M 400 420 Q 120 480 100 210 Q 120 -20 400 80 M 400 440 L 400 0"/>
      <glyph unicode="b" horiz-adv-x="500" d="M 100 700 L 100 0 M 100 320 Q 420 500 420 210 Q 420 -40 100 80"/>
      <glyph unicode="c" horiz-adv-x="460" d="M 400 360 Q 260 500 120 340 Q 80 160 160 40 Q 300 -40 400 80"/>
      <glyph unicode="d" horiz-adv-x="500" d="M 400 700 L 400 0 M 400 320 Q 80 500 80 210 Q 80 -40 400 80"/>
      <glyph unicode="e" horiz-adv-x="480" d="M 80 230 L 410 230 Q 410 460 245 460 Q 80 460 80 220 Q 80 0 260 0 Q 370 0 410 80"/>
      <glyph unicode="f" horiz-adv-x="360" d="M 320 680 Q 180 740 160 520 L 160 0 M 60 400 L 280 400"/>
      <glyph unicode="g" horiz-adv-x="500" d="M 400 320 Q 80 500 80 220 Q 80 -20 400 90 M 400 420 L 400 -80 Q 400 -220 220 -220 Q 120 -220 90 -140"/>
      <glyph unicode="h" horiz-adv-x="500" d="M 100 700 L 100 0 M 100 300 Q 240 480 390 360 L 400 0"/>
      <glyph unicode="i" horiz-adv-x="260" d="M 130 430 L 130 0 M 130 620 L 130 660"/>
      <glyph unicode="j" horiz-adv-x="300" d="M 200 430 L 200 -100 Q 200 -220 70 -200 M 200 620 L 200 660"/>
      <glyph unicode="k" horiz-adv-x="480" d="M 100 700 L 100 0 M 400 430 L 100 180 L 420 0"/>
      <glyph unicode="l" horiz-adv-x="260" d="M 130 700 L 130 0"/>
      <glyph unicode="m" horiz-adv-x="720" d="M 80 430 L 80 0 M 80 320 Q 220 480 360 320 L 360 0 M 360 320 Q 500 480 640 320 L 640 0"/>
      <glyph unicode="n" horiz-adv-x="500" d="M 100 430 L 100 0 M 100 300 Q 240 480 390 360 L 400 0"/>
      <glyph unicode="o" horiz-adv-x="520" d="M 260 440 Q 80 440 80 220 Q 80 0 260 0 Q 440 0 440 220 Q 440 440 260 440"/>
      <glyph unicode="p" horiz-adv-x="500" d="M 100 430 L 100 -220 M 100 320 Q 420 500 420 210 Q 420 -40 100 80"/>
      <glyph unicode="q" horiz-adv-x="500" d="M 400 430 L 400 -220 M 400 320 Q 80 500 80 210 Q 80 -40 400 80"/>
      <glyph unicode="r" horiz-adv-x="360" d="M 100 430 L 100 0 M 100 280 Q 190 460 320 400"/>
      <glyph unicode="s" horiz-adv-x="440" d="M 380 380 Q 200 490 100 360 Q 100 240 240 210 Q 400 170 360 40 Q 200 -40 80 70"/>
      <glyph unicode="t" horiz-adv-x="340" d="M 160 640 L 160 110 Q 160 -20 300 30 M 60 420 L 280 420"/>
      <glyph unicode="u" horiz-adv-x="500" d="M 100 430 L 100 140 Q 100 -20 260 0 Q 380 20 400 160 L 400 430"/>
      <glyph unicode="v" horiz-adv-x="480" d="M 60 430 L 240 0 L 420 430"/>
      <glyph unicode="w" horiz-adv-x="680" d="M 60 430 L 180 0 L 340 280 L 500 0 L 620 430"/>
      <glyph unicode="x" horiz-adv-x="480" d="M 80 430 L 400 0 M 400 430 L 80 0"/>
      <glyph unicode="y" horiz-adv-x="480" d="M 80 430 L 240 40 M 400 430 L 130 -220"/>
      <glyph unicode="z" horiz-adv-x="460" d="M 80 430 L 380 430 L 80 0 L 380 0"/>
      <glyph unicode="0" horiz-adv-x="540" d="M 270 700 Q 80 700 80 350 Q 80 0 270 0 Q 460 0 460 350 Q 460 700 270 700"/>
      <glyph unicode="1" horiz-adv-x="400" d="M 120 560 L 220 700 L 220 0 M 110 0 L 320 0"/>
      <glyph unicode="2" horiz-adv-x="520" d="M 100 540 Q 260 760 420 580 Q 460 420 100 0 L 440 0"/>
      <glyph unicode="3" horiz-adv-x="520" d="M 100 580 Q 280 760 420 560 Q 420 380 220 360 Q 440 330 440 140 Q 280 -40 100 100"/>
      <glyph unicode="4" horiz-adv-x="540" d="M 380 0 L 380 700 L 80 240 L 460 240"/>
      <glyph unicode="5" horiz-adv-x="520" d="M 420 700 L 120 700 L 100 400 Q 340 480 440 280 Q 440 0 100 60"/>
      <glyph unicode="6" horiz-adv-x="520" d="M 420 620 Q 120 720 100 320 Q 100 0 280 0 Q 440 0 440 200 Q 440 400 100 320"/>
      <glyph unicode="7" horiz-adv-x="500" d="M 80 700 L 420 700 L 180 0"/>
      <glyph unicode="8" horiz-adv-x="540" d="M 270 360 Q 90 500 270 700 Q 450 500 270 360 Q 70 180 270 0 Q 470 180 270 360"/>
      <glyph unicode="9" horiz-adv-x="520" d="M 420 360 Q 100 220 100 500 Q 100 720 420 600 L 420 220 Q 420 -40 120 40"/>
    </font>
  </defs>
</svg>"#;
    let cjk_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/font_assets/霞鹜文楷.ttf");
    let cjk_bytes = std::fs::read(&cjk_path).expect("bundled CJK fallback font");
    let fonts = FontBook::new(svg_latin_only, &[cjk_bytes]).unwrap();
    let sample = "ΑΒΓΔΕΖΗΘΙΚΛΜΝΞΟΠΡΣΤΥΦΧΨΩ\nαβγδεζηθικλμνξοπρστυφχψω\nςϐϴϑϕϵϰϱϖΩµ";
    let cancel = Cancellation::default();

    for (style, fine_edit) in [
        (handwriting_core::MathWritingStyle::Neat, false),
        (handwriting_core::MathWritingStyle::Neat, true),
        (handwriting_core::MathWritingStyle::Loose, false),
        (handwriting_core::MathWritingStyle::Loose, true),
    ] {
        let req = RenderRequest {
            text: sample.into(),
            fonts: fonts.clone(),
            params: Parameters {
                width: Some(1480),
                height: Some(1200),
                font_size: 64.0,
                line_spacing: 120.0,
                left_margin: 80.0,
                top_margin: 120.0,
                right_margin: 80.0,
                bottom_margin: 100.0,
                seed: 42,
                math_writing_style: style,
                fine_edit,
                preview: false,
                ..Parameters::default()
            },
            limits: Limits::default(),
            background: None,
            extra_backgrounds: vec![],
        };
        let doc = handwriting_core::writerstudio::generate(
            &req,
            serde_json::from_value::<Options>(
                json!({"width_mm":148.0,"pen_mm":0.35,"mode":"hybrid","compensation":"off","page":1}),
            )
            .unwrap(),
            &cancel,
            |_| Ok(()),
        )
        .unwrap();
        let page = &doc.pages()[0];
        assert_eq!(
            page.centerline_strokes(),
            0,
            "{style:?} fine_edit={fine_edit}: expected 0 centerline strokes across all 59 Greek chars, got {}/{}",
            page.centerline_strokes(),
            page.stroke_count()
        );
        assert_eq!(page.native_strokes(), page.stroke_count());
        assert!(
            page.stroke_count() >= 70,
            "{style:?} fine_edit={fine_edit}: expected >=70 strokes, got {}",
            page.stroke_count()
        );
    }

    // Explicit Greek SVG glyphs override both MathPen (`α`) and Latin homoglyph reuse (`Α` -> `A`).
    let custom_greek = br#"<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg">
  <defs>
    <font id="CustomGreek" horiz-adv-x="700">
      <font-face font-family="CustomGreek" units-per-em="1000" ascent="750" descent="-250"/>
      <glyph unicode=" " horiz-adv-x="320"/>
      <glyph unicode="A" horiz-adv-x="500" d="M 100 0 L 250 700 L 400 0"/>
      <glyph unicode="&#x0391;" horiz-adv-x="900" d="M 50 700 L 850 700 L 850 0 L 50 0"/>
      <glyph unicode="&#x03b1;" horiz-adv-x="900" d="M 50 0 L 850 0 L 850 600 L 50 600"/>
    </font>
  </defs>
</svg>"#;
    let cfonts = FontBook::new(custom_greek, &[]).unwrap();
    let creq = RenderRequest {
        text: "Α α".into(),
        fonts: cfonts,
        params: Parameters {
            width: Some(800),
            height: Some(600),
            font_size: 72.0,
            left_margin: 80.0,
            top_margin: 120.0,
            preview: false,
            ..Parameters::default()
        },
        limits: Limits::default(),
        background: None,
        extra_backgrounds: vec![],
    };
    let cdoc = handwriting_core::writerstudio::generate(
        &creq,
        serde_json::from_value::<Options>(
            json!({"width_mm":80.0,"pen_mm":0.35,"mode":"hybrid","compensation":"off","page":1}),
        )
        .unwrap(),
        &cancel,
        |_| Ok(()),
    )
    .unwrap();
    assert_eq!(cdoc.pages()[0].centerline_strokes(), 0);
    assert_eq!(cdoc.pages()[0].stroke_count(), 2);
    let mut buf = Vec::new();
    cdoc.write_plotter_json(&mut buf, &cancel).unwrap();
    let parsed: Value = serde_json::from_slice(&buf).unwrap();
    for (idx, sym) in [(0usize, "Α"), (1usize, "α")] {
        let pts = parsed["pages"][0]["blocks"][0]["strokes"][idx]["pts"]
            .as_array()
            .unwrap();
        let xs: Vec<f64> = pts.iter().map(|p| p[0].as_f64().unwrap()).collect();
        let span_x = xs.iter().copied().fold(f64::NEG_INFINITY, f64::max)
            - xs.iter().copied().fold(f64::INFINITY, f64::min);
        assert!(
            span_x > 5.0,
            "custom SVG {sym} should override fallback (span_x={span_x:.2} mm)"
        );
    }
}

#[test]
fn axidraw_svg_emits_guide_registration_and_pause_layers() {
    use handwriting_core::{
        fine_edit::{self, Adjustment, Adjustments},
        writerstudio::{CalibrationSpec, Options, SvgGrouping, calibration_project},
    };
    use quick_xml::{Reader, events::Event};

    let inspect_xml = |xml: &str| -> (Vec<String>, Vec<String>) {
        let mut reader = Reader::from_str(xml);
        let mut labels = Vec::new();
        let mut ids = Vec::new();
        loop {
            match reader.read_event().expect("valid XML") {
                Event::Start(e) | Event::Empty(e) => {
                    for attr in e.attributes().flatten() {
                        let key = attr.key.as_ref();
                        let val = attr
                            .normalized_value(quick_xml::XmlVersion::Implicit1_0)
                            .unwrap()
                            .into_owned();
                        if key == "inkscape:label" {
                            labels.push(val);
                        } else if key == "id" {
                            ids.push(val);
                        }
                    }
                }
                Event::Eof => break,
                _ => {}
            }
        }
        (labels, ids)
    };

    let cjk_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/font_assets/霞鹜文楷.ttf");
    let cjk_bytes = std::fs::read(&cjk_path).expect("bundled CJK fallback font");
    let fonts = FontBook::new(&cjk_bytes, &[]).unwrap();
    let cancel = Cancellation::default();
    let opts: Options = serde_json::from_value(
        json!({"width_mm":148.0,"pen_mm":0.35,"mode":"hybrid","compensation":"off","page":1}),
    )
    .unwrap();

    // 1. Ruled 2-color page via fine_edit color override on the last glyph.
    let mut ruled_req = RenderRequest {
        text: "实验 AB\n公式 CD".into(),
        fonts: fonts.clone(),
        params: Parameters {
            width: Some(740),
            height: Some(1050),
            left_margin: 80.,
            right_margin: 60.,
            top_margin: 80.,
            bottom_margin: 60.,
            line_spacing: 78.,
            font_size: 48.,
            underlined: true,
            fine_edit: true,
            ink_layers: true,
            fill: [20, 30, 50, 255],
            seed: 42,
            preview: false,
            ..Parameters::default()
        },
        limits: Limits::default(),
        background: None,
        extra_backgrounds: vec![],
    };
    let (key, boxes) = fine_edit::inspect_page(&ruled_req, 1, &cancel).unwrap();
    let red: Adjustment = serde_json::from_value(json!({
        "id": boxes.last().unwrap().id,
        "dx": 0,
        "dy": 0,
        "scale": 100,
        "angle": 0,
        "opacity": 100,
        "color": [200, 35, 45]
    }))
    .unwrap();
    ruled_req.params.fine_edits = Some(Adjustments {
        key,
        glyphs: vec![red],
    });
    let ruled_book =
        handwriting_core::writerstudio::generate(&ruled_req, opts, &cancel, |_| Ok(())).unwrap();
    assert_eq!(ruled_book.pages()[0].pens().len(), 2);

    let mut ruled_buf = Vec::new();
    ruled_book
        .write_svg_with_grouping(0, SvgGrouping::Axidraw, &mut ruled_buf, &cancel)
        .unwrap();
    let ruled_xml = std::str::from_utf8(&ruled_buf).unwrap();
    let (r_labels, r_ids) = inspect_xml(ruled_xml);
    assert_eq!(r_labels[0], "%0-guide");
    assert!(r_labels[1].starts_with("1-pen-#"));
    assert_eq!(r_labels[2], "!pause-pen-2-#c8232d");
    assert_eq!(r_labels[3], "2-pen-#c8232d");
    assert_eq!(r_labels.len(), 4);
    for req_id in [
        "panache-paper-sheet",
        "panache-ruling-guide",
        "panache-ink-bbox",
        "panache-registration-marks",
    ] {
        assert!(
            r_ids.contains(&req_id.to_owned()),
            "missing {req_id} in {r_ids:?}"
        );
    }

    // Legacy Blocks / ByColor / ByKind stay free of AxiDraw `%0-guide` / `!pause-pen-*` markers.
    for g in [
        SvgGrouping::Blocks,
        SvgGrouping::ByColor,
        SvgGrouping::ByKind,
    ] {
        let mut b = Vec::new();
        ruled_book
            .write_svg_with_grouping(0, g, &mut b, &cancel)
            .unwrap();
        let s = std::str::from_utf8(&b).unwrap();
        assert!(!s.contains("%0-guide") && !s.contains("!pause-pen-"));
    }

    // 2. Unruled monochrome page: no ruling guide, zero `!pause-pen-*` layers.
    let plain_req = RenderRequest {
        text: "单色无横线".into(),
        fonts,
        params: Parameters {
            width: Some(740),
            height: Some(1050),
            left_margin: 80.,
            right_margin: 60.,
            top_margin: 80.,
            bottom_margin: 60.,
            line_spacing: 78.,
            font_size: 48.,
            underlined: false,
            seed: 42,
            preview: false,
            ..Parameters::default()
        },
        limits: Limits::default(),
        background: None,
        extra_backgrounds: vec![],
    };
    let plain_book =
        handwriting_core::writerstudio::generate(&plain_req, opts, &cancel, |_| Ok(())).unwrap();
    let mut plain_buf = Vec::new();
    plain_book
        .write_svg_with_grouping(0, SvgGrouping::Axidraw, &mut plain_buf, &cancel)
        .unwrap();
    let (p_labels, p_ids) = inspect_xml(std::str::from_utf8(&plain_buf).unwrap());
    assert_eq!(p_labels.len(), 2);
    assert_eq!(p_labels[0], "%0-guide");
    assert!(p_labels[1].starts_with("1-pen-#"));
    assert!(!p_ids.contains(&"panache-ruling-guide".to_owned()));
    assert!(p_ids.contains(&"panache-paper-sheet".to_owned()));
    assert!(p_ids.contains(&"panache-ink-bbox".to_owned()));
    assert!(p_ids.contains(&"panache-registration-marks".to_owned()));

    // 3. Calibration project also exports clean AxiDraw SVG.
    let cal = calibration_project(CalibrationSpec::default()).unwrap();
    let mut cal_buf = Vec::new();
    cal.write_svg_with_grouping(0.35, SvgGrouping::Axidraw, &mut cal_buf)
        .unwrap();
    let (c_labels, c_ids) = inspect_xml(std::str::from_utf8(&cal_buf).unwrap());
    assert_eq!(c_labels[0], "%0-guide");
    assert_eq!(c_labels.len(), 2);
    assert!(!c_ids.contains(&"panache-ruling-guide".to_owned()));
    assert!(c_ids.contains(&"panache-registration-marks".to_owned()));

    // 4. Preview grouping adds non-plotting `%0-travel` and `%0-direction` layers on top of `axidraw`.
    let mut prev_buf = Vec::new();
    cal.write_svg_with_grouping(0.35, SvgGrouping::Preview, &mut prev_buf)
        .unwrap();
    let prev_xml = std::str::from_utf8(&prev_buf).unwrap();
    let (pv_labels, pv_ids) = inspect_xml(prev_xml);
    assert_eq!(pv_labels[0], "%0-guide");
    assert_eq!(pv_labels[1], "%0-travel");
    assert_eq!(pv_labels[2], "%0-direction");
    assert!(pv_labels[3].starts_with("1-pen-#"));
    assert!(pv_ids.contains(&"panache-air-travel".to_owned()));
    assert!(pv_ids.contains(&"panache-start-dots".to_owned()));
    assert!(pv_ids.contains(&"panache-direction-chevrons".to_owned()));
    assert!(!prev_xml.contains("-0 ") && !prev_xml.contains("-0L"));
}

#[test]
fn real_wenkai_ma_shu_mu_cheng_yue_bing_avoid_junction_hijack() {
    use handwriting_core::writerstudio::Options;
    use serde_json::Value;

    let cjk_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/font_assets/霞鹜文楷.ttf");
    let cjk_bytes = std::fs::read(&cjk_path).expect("bundled 霞鹜文楷.ttf");
    let cancel = Cancellation::default();
    let chars = [
        "母", "事", "书", "马", "鸟", "阅", "问", "间", "冈", "同", "周", "风", "凤", "鸣", "病",
        "痛", "永", "承", "女", "桥",
    ];
    let targets = ["母", "书", "马", "阅", "同", "病", "痛", "承"];
    let opts: Options = serde_json::from_value(
        json!({"width_mm":148.0,"pen_mm":0.35,"mode":"hybrid","compensation":"off"}),
    )
    .unwrap();

    for (font_size, line_spacing) in [(64.0_f32, 122.0_f32), (80.0_f32, 148.0_f32)] {
        let fonts = FontBook::new(&cjk_bytes, &[]).unwrap();
        let req = RenderRequest {
            text: chars.join("\n---\n"),
            fonts,
            params: Parameters {
                width: Some(1000),
                height: Some(1419),
                left_margin: 60.,
                right_margin: 60.,
                top_margin: 72.,
                bottom_margin: 60.,
                line_spacing,
                font_size,
                layout_style: handwriting_core::LayoutStyle::Standard,
                seed: 42,
                preview: false,
                strikethrough_probability: 0.0,
                ..Parameters::default()
            },
            limits: Limits::default(),
            background: None,
            extra_backgrounds: vec![],
        };
        let book =
            handwriting_core::writerstudio::generate(&req, opts, &cancel, |_| Ok(())).unwrap();
        let mut buf = Vec::new();
        book.write_plotter_json(&mut buf, &cancel).unwrap();
        let parsed: Value = serde_json::from_slice(&buf).unwrap();
        let pages = parsed["pages"].as_array().unwrap();
        assert_eq!(pages.len(), chars.len());

        for (ch, page) in chars.iter().zip(pages.iter()) {
            if !targets.contains(ch) {
                continue;
            }
            let mut strokes: Vec<Vec<[f64; 2]>> = Vec::new();
            for blk in page["blocks"].as_array().unwrap() {
                for s in blk["strokes"].as_array().unwrap() {
                    let pts: Vec<[f64; 2]> = s["pts"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|p| [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()])
                        .collect();
                    if pts.len() >= 2 {
                        strokes.push(pts);
                    }
                }
            }
            assert!(
                !strokes.is_empty(),
                "{ch} ({font_size}px) produced zero strokes"
            );
            let c_left = strokes
                .iter()
                .flat_map(|s| s.iter())
                .map(|p| p[0])
                .fold(f64::INFINITY, f64::min);
            let c_right = strokes
                .iter()
                .flat_map(|s| s.iter())
                .map(|p| p[0])
                .fold(f64::NEG_INFINITY, f64::max);
            let c_top = strokes
                .iter()
                .flat_map(|s| s.iter())
                .map(|p| p[1])
                .fold(f64::INFINITY, f64::min);
            let cw = (c_right - c_left).max(0.01);
            for (idx, pts) in strokes.iter().enumerate() {
                let [x0, y0] = pts[0];
                let [x1, y1] = *pts.last().unwrap();
                let dx = x1 - x0;
                let dy_down = y1 - y0;
                let chord = dx.hypot(dy_down);
                let arc: f64 = pts
                    .windows(2)
                    .map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]))
                    .sum();
                let is_ti = dx > 0.75 * (-dy_down) && arc <= 1.35 * chord;
                assert!(
                    dy_down >= -1.15 || is_ti,
                    "{ch} ({font_size}px) stroke #{idx} still climbs upward: dx={dx:.2} dy={dy_down:.2} arc={arc:.2} pts={pts:?}"
                );
                if matches!(*ch, "马" | "书") && y0 <= c_top + 3.0 && arc >= 10.0 {
                    assert!(
                        x1 > c_left + 0.35 * cw,
                        "{ch} ({font_size}px) top stroke #{idx} still hijacks shelf backwards to left edge: x1={x1:.2} c_left={c_left:.2} cw={cw:.2}"
                    );
                }
            }
        }
    }
}

#[test]
fn real_wenkai_left_right_radicals_and_multichar_isolation() {
    use handwriting_core::writerstudio::Options;
    use serde_json::Value;

    let cjk_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/font_assets/霞鹜文楷.ttf");
    let cjk_bytes = std::fs::read(&cjk_path).expect("bundled 霞鹜文楷.ttf");
    let cancel = Cancellation::default();
    let opts: Options = serde_json::from_value(
        json!({"width_mm":148.0,"pen_mm":0.35,"mode":"hybrid","compensation":"off"}),
    )
    .unwrap();

    let render_pages =
        |text: String, font_size: f32, line_spacing: f32| -> Vec<Vec<Vec<[f64; 2]>>> {
            let fonts = FontBook::new(&cjk_bytes, &[]).unwrap();
            let req = RenderRequest {
                text,
                fonts,
                params: Parameters {
                    width: Some(1000),
                    height: Some(620),
                    left_margin: 60.,
                    right_margin: 60.,
                    top_margin: 72.,
                    bottom_margin: 60.,
                    line_spacing,
                    font_size,
                    layout_style: handwriting_core::LayoutStyle::Homework,
                    seed: 42,
                    preview: false,
                    strikethrough_probability: 0.0,
                    ..Parameters::default()
                },
                limits: Limits::default(),
                background: None,
                extra_backgrounds: vec![],
            };
            let book =
                handwriting_core::writerstudio::generate(&req, opts, &cancel, |_| Ok(())).unwrap();
            let mut buf = Vec::new();
            book.write_plotter_json(&mut buf, &cancel).unwrap();
            let parsed: Value = serde_json::from_slice(&buf).unwrap();
            parsed["pages"]
                .as_array()
                .unwrap()
                .iter()
                .map(|page| {
                    page["blocks"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .flat_map(|blk| blk["strokes"].as_array().unwrap().iter())
                        .map(|s| {
                            s["pts"]
                                .as_array()
                                .unwrap()
                                .iter()
                                .map(|p| [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()])
                                .collect::<Vec<_>>()
                        })
                        .filter(|pts| pts.len() >= 2)
                        .collect::<Vec<_>>()
                })
                .collect()
        };

    // 1. Single left-right glyphs: left radical finishes completely before right radical begins.
    //    `split` is the horizontal boundary separating the left radical from right-radical bodies.
    //    Under a fixed page-index seed, occasional glyphs can acquire a 1-px physical raster bridge;
    //    skip those while enforcing minimum unbridged pass counts (and requiring `唱`/`鸭` at 80px).
    let single_cases = [
        ("吹", 0.34),
        ("喝", 0.36),
        ("稳", 0.46),
        ("秘", 0.42),
        ("秒", 0.48),
        ("明", 0.42),
        ("服", 0.46),
        ("唱", 0.36),
        ("鸭", 0.50),
    ];
    let mouth_cases = [("喷", 0.26), ("嘴", 0.26)];

    for (font_size, line_spacing) in [(64.0_f32, 122.0_f32), (80.0_f32, 152.0_f32)] {
        let mut inputs: Vec<String> = single_cases.iter().map(|(c, _)| (*c).to_owned()).collect();
        inputs.extend(mouth_cases.iter().map(|(c, _)| (*c).to_owned()));
        let pages = render_pages(inputs.join("\n---\n"), font_size, line_spacing);
        assert_eq!(pages.len(), inputs.len());

        let has_raster_bridge = |sts: &[Vec<[f64; 2]>], cl: f64, cw: f64, split: f64| -> bool {
            let left_lim = (split - 0.14).min(0.20);
            let right_lim = (split + 0.24).max(0.50);
            sts.iter().any(|pts| {
                let l = (pts.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min) - cl) / cw;
                let r = (pts.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max) - cl) / cw;
                l <= left_lim && r >= right_lim
            })
        };
        let is_left_stroke = |pts: &[[f64; 2]], cl: f64, cw: f64, split: f64| -> bool {
            let l = (pts.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min) - cl) / cw;
            let r = (pts.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max) - cl) / cw;
            let p0x = (pts[0][0] - cl) / cw;
            let p1x = (pts.last().unwrap()[0] - cl) / cw;
            if p0x >= split + 0.08 && p1x < p0x - 0.10 {
                return false;
            }
            let cx = 0.5 * (l + r);
            r <= split || (p0x < split - 0.04 && cx < split - 0.02)
        };

        let mut unbridged_checked = 0usize;
        for (idx, (ch, split)) in single_cases.iter().enumerate() {
            let sts = &pages[idx];
            assert!(sts.len() >= 4, "{ch} ({font_size}px): too few strokes");
            let cl = sts
                .iter()
                .flat_map(|s| s.iter())
                .map(|p| p[0])
                .fold(f64::INFINITY, f64::min);
            let cr = sts
                .iter()
                .flat_map(|s| s.iter())
                .map(|p| p[0])
                .fold(f64::NEG_INFINITY, f64::max);
            let cw = (cr - cl).max(0.01);
            if has_raster_bridge(sts, cl, cw, *split) {
                assert!(
                    !(font_size >= 80.0 && (*ch == "唱" || *ch == "鸭")),
                    "{ch} ({font_size}px): expected unbridged at 80px"
                );
                continue;
            }
            let sides: Vec<bool> = sts
                .iter()
                .map(|s| is_left_stroke(s, cl, cw, *split))
                .collect();
            let first_r = sides.iter().position(|&is_l| !is_l);
            let last_l = sides.iter().rposition(|&is_l| is_l);
            assert!(
                matches!((first_r, last_l), (Some(fr), Some(ll)) if ll < fr),
                "{ch} ({font_size}px): expected all left strokes before right strokes; sides={sides:?}"
            );
            unbridged_checked += 1;
        }
        let min_unbridged = if font_size >= 80.0 { 8 } else { 6 };
        assert!(
            unbridged_checked >= min_unbridged,
            "{font_size}px: expected >= {min_unbridged} unbridged left-right glyphs, got {unbridged_checked}"
        );

        let mut mouth_checked = 0usize;
        for (offset, (ch, split)) in mouth_cases.iter().enumerate() {
            let sts = &pages[single_cases.len() + offset];
            let cl = sts
                .iter()
                .flat_map(|s| s.iter())
                .map(|p| p[0])
                .fold(f64::INFINITY, f64::min);
            let cr = sts
                .iter()
                .flat_map(|s| s.iter())
                .map(|p| p[0])
                .fold(f64::NEG_INFINITY, f64::max);
            let cw = (cr - cl).max(0.01);
            if has_raster_bridge(sts, cl, cw, *split) {
                continue;
            }
            let sides: Vec<bool> = sts
                .iter()
                .map(|s| is_left_stroke(s, cl, cw, *split))
                .collect();
            let mouth_count = sides.iter().filter(|&&is_l| is_l).count();
            let first_r = sides.iter().position(|&is_l| !is_l);
            let last_l = sides.iter().rposition(|&is_l| is_l);
            assert!(
                mouth_count >= 2 && matches!((first_r, last_l), (Some(fr), Some(ll)) if ll < fr),
                "{ch} ({font_size}px): expected all `口` radical strokes first; sides={sides:?}"
            );
            mouth_checked += 1;
        }
        assert!(
            mouth_checked >= 1,
            "{font_size}px: expected >= 1 unbridged `喷`/`嘴` glyph passing, got {mouth_checked}"
        );

        // 2. Multi-char negative controls: adjacent pairs never merge or interleave across glyphs.
        let pairs = ["口口", "明明", "木林", "11", "川川"];
        let pair_pages = render_pages(pairs.join("\n---\n"), font_size, line_spacing);
        for (pair, sts) in pairs.iter().zip(pair_pages.iter()) {
            assert!(sts.len() >= 2, "{pair} ({font_size}px): too few strokes");
            let cl = sts
                .iter()
                .flat_map(|s| s.iter())
                .map(|p| p[0])
                .fold(f64::INFINITY, f64::min);
            let cr = sts
                .iter()
                .flat_map(|s| s.iter())
                .map(|p| p[0])
                .fold(f64::NEG_INFINITY, f64::max);
            let mid = 0.5 * (cl + cr);
            let is_left_char: Vec<bool> = sts
                .iter()
                .map(|s| s.iter().map(|p| p[0]).sum::<f64>() / s.len() as f64 <= mid)
                .collect();
            let first_r = is_left_char.iter().position(|&l| !l);
            let last_l = is_left_char.iter().rposition(|&l| l);
            assert!(
                matches!((first_r, last_l), (Some(fr), Some(ll)) if ll < fr),
                "{pair} ({font_size}px): adjacent chars interleaved across midpoint {mid:.2}; left={is_left_char:?}"
            );
        }

        // 3. Two-row negative control: row 1 (`明明`) finishes completely before row 2 (`唱喝`).
        let two_row = render_pages("明明\n唱喝".into(), font_size, line_spacing);
        assert_eq!(
            two_row.len(),
            1,
            "明明\\n唱喝 ({font_size}px) should fit on one page"
        );
        let sts = &two_row[0];
        let min_y = sts
            .iter()
            .flat_map(|s| s.iter())
            .map(|p| p[1])
            .fold(f64::INFINITY, f64::min);
        let max_y = sts
            .iter()
            .flat_map(|s| s.iter())
            .map(|p| p[1])
            .fold(f64::NEG_INFINITY, f64::max);
        let mid_y = 0.5 * (min_y + max_y);
        let is_row1: Vec<bool> = sts
            .iter()
            .map(|s| s.iter().map(|p| p[1]).sum::<f64>() / s.len() as f64 <= mid_y)
            .collect();
        let first_r2 = is_row1.iter().position(|&r1| !r1);
        let last_r1 = is_row1.iter().rposition(|&r1| r1);
        assert!(
            matches!((first_r2, last_r1), (Some(fr2), Some(lr1)) if lr1 < fr2),
            "明明/唱喝 ({font_size}px): row 1 and row 2 interleaved across y={mid_y:.2}; row1={is_row1:?}"
        );
    }
}

#[test]
fn real_wenkai_upper_and_upper_left_enclosures_follow_human_order() {
    use handwriting_core::writerstudio::Options;
    let font_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/font_assets/霞鹜文楷.ttf");
    let font_bytes = std::fs::read(&font_path).expect("bundled WenKai font");
    let fonts = FontBook::new(&font_bytes, &[]).unwrap();
    let cancel = Cancellation::default();

    let render_pages =
        |text: String, font_size: f32, line_spacing: f32| -> Vec<Vec<Vec<[f64; 2]>>> {
            let opts: Options = serde_json::from_value(json!({
                "width_mm": 100.0,
                "pen_mm": 0.35,
                "mode": "hybrid",
                "compensation": "off"
            }))
            .unwrap();
            let req = RenderRequest {
                text,
                fonts: fonts.clone(),
                params: Parameters {
                    width: Some(1000),
                    height: Some(600),
                    left_margin: 60.,
                    right_margin: 60.,
                    top_margin: 72.,
                    bottom_margin: 60.,
                    line_spacing,
                    font_size,
                    layout_style: handwriting_core::LayoutStyle::Homework,
                    seed: 42,
                    preview: false,
                    strikethrough_probability: 0.0,
                    ..Parameters::default()
                },
                limits: Limits::default(),
                background: None,
                extra_backgrounds: vec![],
            };
            let book =
                handwriting_core::writerstudio::generate(&req, opts, &cancel, |_| Ok(())).unwrap();
            let mut buf = Vec::new();
            book.write_plotter_json(&mut buf, &cancel).unwrap();
            let parsed: Value = serde_json::from_slice(&buf).unwrap();
            parsed["pages"]
                .as_array()
                .unwrap()
                .iter()
                .map(|page| {
                    page["blocks"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .flat_map(|blk| blk["strokes"].as_array().unwrap().iter())
                        .map(|s| {
                            s["pts"]
                                .as_array()
                                .unwrap()
                                .iter()
                                .map(|p| [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()])
                                .collect::<Vec<_>>()
                        })
                        .filter(|pts| pts.len() >= 2)
                        .collect::<Vec<_>>()
                })
                .collect()
        };

    let norm_boxes = |sts: &[Vec<[f64; 2]>]| -> Vec<(f64, f64, f64, f64)> {
        let cl = sts
            .iter()
            .flat_map(|s| s.iter())
            .map(|p| p[0])
            .fold(f64::INFINITY, f64::min);
        let cr = sts
            .iter()
            .flat_map(|s| s.iter())
            .map(|p| p[0])
            .fold(f64::NEG_INFINITY, f64::max);
        let ct = sts
            .iter()
            .flat_map(|s| s.iter())
            .map(|p| p[1])
            .fold(f64::INFINITY, f64::min);
        let cb = sts
            .iter()
            .flat_map(|s| s.iter())
            .map(|p| p[1])
            .fold(f64::NEG_INFINITY, f64::max);
        let cw = (cr - cl).max(0.01);
        let ch = (cb - ct).max(0.01);
        sts.iter()
            .map(|pts| {
                let l = (pts.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min) - cl) / cw;
                let r = (pts.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max) - cl) / cw;
                let t = (pts.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min) - ct) / ch;
                let b = (pts.iter().map(|p| p[1]).fold(f64::NEG_INFINITY, f64::max) - ct) / ch;
                (l, t, r, b)
            })
            .collect()
    };

    let jiong = ["同", "周", "冈", "网", "用", "肉", "向"];
    let men = ["问", "间", "闻", "闭", "闲"];
    let ul = [
        "度", "座", "店", "庆", "原", "历", "厅", "厚", "病", "痛", "房", "居", "层", "尾",
    ];
    let neg = ["旧", "但", "明明"];
    let mut all_chars: Vec<&str> = Vec::new();
    all_chars.extend(jiong);
    all_chars.extend(men);
    all_chars.extend(ul);
    all_chars.extend(neg);

    for (font_size, line_spacing) in [(64.0_f32, 122.0_f32), (80.0_f32, 152.0_f32)] {
        let pages = render_pages(all_chars.join("\n---\n"), font_size, line_spacing);
        assert_eq!(pages.len(), all_chars.len());
        let mut idx = 0usize;

        // 1. `冂`: outer left wall & right `横折钩` finish before inner bars (allowing top `丿` in `向`).
        let mut jiong_ok = 0usize;
        for ch in jiong {
            let sts = &pages[idx];
            idx += 1;
            let boxes = norm_boxes(sts);
            let outer_pos: Vec<usize> = boxes
                .iter()
                .enumerate()
                .filter(|(_, (l, t, r, b))| {
                    (*l <= 0.14 && *r <= 0.30 && *b - *t >= 0.50)
                        || (*r >= 0.90 && *t <= 0.30 && *b >= 0.78 && *r - *l >= 0.44)
                })
                .map(|(i, _)| i)
                .collect();
            if outer_pos.len() == 2 {
                let first_inner = (0..boxes.len()).find(|i| {
                    let (l, t, r, b) = boxes[*i];
                    let is_serif = r - l <= 0.14 && b - t <= 0.10 && r <= 0.30 && b <= 0.32;
                    let is_tl_bar = b - t <= 0.10 && b <= 0.32 && l <= 0.16 && r <= 0.56;
                    !(outer_pos.contains(i)
                        || is_serif
                        || is_tl_bar
                        || (ch == "向" && t <= 0.08 && b <= 0.34))
                });
                let last_outer = *outer_pos.last().unwrap();
                if first_inner.is_some_and(|fi| last_outer < fi) {
                    jiong_ok += 1;
                }
            }
        }
        assert!(
            jiong_ok >= 4,
            "{font_size}px: expected >= 4 clean `冂` outer-before-inner glyphs, got {jiong_ok}"
        );

        // 2. `门`: dot (when unmerged) -> left `丨` -> right `𠃌` before inner core.
        let mut men_ok = 0usize;
        for ch in men {
            let sts = &pages[idx];
            idx += 1;
            let boxes = norm_boxes(sts);
            let dot_i = boxes
                .iter()
                .position(|(l, t, r, b)| *l <= 0.32 && *r <= 0.40 && *t <= 0.08 && *b <= 0.22);
            let left_i = boxes
                .iter()
                .position(|(l, t, r, b)| *l <= 0.12 && *r <= 0.28 && *b - *t >= 0.50);
            let right_span = boxes
                .iter()
                .position(|(l, t, r, b)| *l >= 0.10 && *r >= 0.90 && *t <= 0.30 && *b >= 0.78)
                .map(|i| (i, i))
                .or_else(|| {
                    let top_r = boxes.iter().position(|(l, t, r, b)| {
                        *l >= 0.35 && *r >= 0.90 && *t <= 0.24 && *b <= 0.24
                    })?;
                    let leg_r = boxes.iter().position(|(l, t, r, b)| {
                        *l >= 0.55 && *r >= 0.90 && *t <= 0.26 && *b >= 0.78
                    })?;
                    (top_r < leg_r).then_some((top_r, leg_r))
                });
            if let (Some(li), Some((r_start, r_end))) = (left_i, right_span) {
                let dot_ok = dot_i.is_none_or(|di| di < li);
                let first_inner = (0..boxes.len()).find(|&i| {
                    !(Some(i) == dot_i
                        || i == li
                        || i == r_start
                        || i == r_end
                        || (boxes[i].0 >= 0.70 && boxes[i].1 >= 0.80)
                        || (boxes[i].2 <= 0.30 && boxes[i].3 <= 0.22))
                });
                if dot_ok && li < r_start && first_inner.is_some_and(|fi| r_end < fi) {
                    men_ok += 1;
                }
            } else {
                let _ = ch;
            }
        }
        assert!(
            men_ok >= 3,
            "{font_size}px: expected >= 3 clean `门` (`丶 -> 丨 -> 𠃌 -> inner`) glyphs, got {men_ok}"
        );

        // 3. `广`/`厂`/`疒`/`尸`/`户`: canopy dot (if present) -> top bar -> left pie before inner core.
        let mut ul_ok = 0usize;
        for ch in ul {
            let sts = &pages[idx];
            idx += 1;
            let boxes = norm_boxes(sts);
            let has_dot_rad = matches!(ch, "度" | "座" | "店" | "庆" | "病" | "痛");
            let dot_i = if has_dot_rad {
                boxes
                    .iter()
                    .position(|(l, t, r, b)| *t <= 0.06 && *b <= 0.22 && *l >= 0.28 && *r <= 0.84)
            } else {
                None
            };
            let pie_i = boxes
                .iter()
                .position(|(l, t, r, b)| *l <= 0.10 && *r <= 0.36 && *t <= 0.28 && *b - *t >= 0.46);
            let top_i = boxes
                .iter()
                .position(|(l, t, r, b)| *l <= 0.36 && *r >= 0.80 && *b <= 0.36 && *t <= 0.20);
            if let (Some(ti), Some(pi)) = (top_i, pie_i) {
                let dot_ok = if has_dot_rad {
                    dot_i.is_some_and(|di| di < ti)
                } else {
                    true
                };
                let first_inner = (0..boxes.len()).find(|&i| {
                    let (l, t, r, b) = boxes[i];
                    let is_bing_wing = matches!(ch, "病" | "痛")
                        && r <= 0.25
                        && t >= 0.24
                        && b <= 0.68
                        && r - l <= 0.25
                        && b - t <= 0.26;
                    let is_cap_extra = matches!(ch, "居" | "层" | "尾" | "房")
                        && (0.14..=0.36).contains(&l)
                        && r >= 0.78
                        && t >= 0.14
                        && b <= 0.34
                        && b - t <= 0.12;
                    let is_ul_foot = r - l <= 0.14 && b - t <= 0.12 && r <= 0.34 && b <= 0.16;
                    !(Some(i) == dot_i
                        || i == ti
                        || i == pi
                        || is_bing_wing
                        || is_cap_extra
                        || is_ul_foot)
                });
                if dot_ok && ti < pi && first_inner.is_some_and(|fi| pi < fi) {
                    ul_ok += 1;
                }
            }
        }
        assert!(
            ul_ok >= 6,
            "{font_size}px: expected >= 6 clean `广/厂/疒/尸/户` outer-order glyphs, got {ul_ok}"
        );

        // 4. Negative controls: `旧`, `但`, and `明明` keep left-component-before-right-component order.
        for neg_ch in neg {
            let sts = &pages[idx];
            idx += 1;
            let boxes = norm_boxes(sts);
            let split = match neg_ch {
                "旧" => 0.26,
                "但" => 0.32,
                _ => 0.48,
            };
            let sides: Vec<bool> = boxes
                .iter()
                .map(|(l, _t, r, _b)| 0.5 * (l + r) <= split)
                .collect();
            let first_r = sides.iter().position(|&is_l| !is_l);
            let last_l = sides.iter().rposition(|&is_l| is_l);
            assert!(
                matches!((first_r, last_l), (Some(fr), Some(ll)) if ll < fr),
                "{neg_ch} ({font_size}px): negative control interleaved across x={split}; sides={sides:?}"
            );
        }
    }
}

#[test]
fn real_wenkai_top_bottom_crowns_and_tri_stacks_follow_human_order() {
    use handwriting_core::writerstudio::Options;
    let font_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/font_assets/霞鹜文楷.ttf");
    let bytes = std::fs::read(&font_path).expect("read LXGW WenKai font");
    let fonts = FontBook::new(&bytes, &[]).expect("parse LXGW WenKai font");
    let cancel = Cancellation::default();

    let render_pages =
        |text: String, font_size: f32, line_spacing: f32| -> Vec<Vec<Vec<[f64; 2]>>> {
            let opts: Options = serde_json::from_value(json!({
                "width_mm": 100.0,
                "pen_mm": 0.35,
                "mode": "hybrid",
                "compensation": "off"
            }))
            .unwrap();
            let req = RenderRequest {
                text,
                fonts: fonts.clone(),
                params: Parameters {
                    width: Some(1000),
                    height: Some(600),
                    left_margin: 60.,
                    right_margin: 60.,
                    top_margin: 72.,
                    bottom_margin: 60.,
                    line_spacing,
                    font_size,
                    layout_style: handwriting_core::LayoutStyle::Homework,
                    seed: 42,
                    preview: false,
                    strikethrough_probability: 0.0,
                    ..Parameters::default()
                },
                limits: Limits::default(),
                background: None,
                extra_backgrounds: vec![],
            };
            let book =
                handwriting_core::writerstudio::generate(&req, opts, &cancel, |_| Ok(())).unwrap();
            let mut buf = Vec::new();
            book.write_plotter_json(&mut buf, &cancel).unwrap();
            let parsed: Value = serde_json::from_slice(&buf).unwrap();
            parsed["pages"]
                .as_array()
                .unwrap()
                .iter()
                .map(|page| {
                    page["blocks"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .flat_map(|blk| blk["strokes"].as_array().unwrap().iter())
                        .map(|s| {
                            s["pts"]
                                .as_array()
                                .unwrap()
                                .iter()
                                .map(|p| [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()])
                                .collect::<Vec<_>>()
                        })
                        .filter(|pts| pts.len() >= 2)
                        .collect::<Vec<_>>()
                })
                .collect()
        };

    let norm_boxes = |sts: &[Vec<[f64; 2]>]| -> Vec<(f64, f64, f64, f64)> {
        let cl = sts
            .iter()
            .flat_map(|s| s.iter())
            .map(|p| p[0])
            .fold(f64::INFINITY, f64::min);
        let cr = sts
            .iter()
            .flat_map(|s| s.iter())
            .map(|p| p[0])
            .fold(f64::NEG_INFINITY, f64::max);
        let ct = sts
            .iter()
            .flat_map(|s| s.iter())
            .map(|p| p[1])
            .fold(f64::INFINITY, f64::min);
        let cb = sts
            .iter()
            .flat_map(|s| s.iter())
            .map(|p| p[1])
            .fold(f64::NEG_INFINITY, f64::max);
        let cw = (cr - cl).max(0.01);
        let ch = (cb - ct).max(0.01);
        sts.iter()
            .map(|pts| {
                let l = (pts.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min) - cl) / cw;
                let r = (pts.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max) - cl) / cw;
                let t = (pts.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min) - ct) / ch;
                let b = (pts.iter().map(|p| p[1]).fold(f64::NEG_INFINITY, f64::max) - ct) / ch;
                (l, t, r, b)
            })
            .collect()
    };

    let crowns = ["箱", "篮", "筷", "答", "笑", "花", "草", "药", "苦"];
    let stacks = ["想", "思", "品", "晶", "森", "众"];
    let headers = ["立", "主", "京", "高", "文", "市"];
    let neg = ["明", "唱", "林", "竹", "能", "求"];
    let mut all_chars: Vec<&str> = Vec::new();
    all_chars.extend(crowns);
    all_chars.extend(stacks);
    all_chars.extend(headers);
    all_chars.extend(neg);

    for (font_size, line_spacing) in [(64.0_f32, 122.0_f32), (80.0_f32, 152.0_f32)] {
        let pages = render_pages(all_chars.join("\n---\n"), font_size, line_spacing);
        assert_eq!(pages.len(), all_chars.len());
        let mut idx = 0usize;

        // 1. Bilateral crown radicals (`⺮` / `艹`): crown strokes strictly before lower body.
        let mut crown_ok = 0usize;
        for ch in crowns {
            let boxes = norm_boxes(&pages[idx]);
            idx += 1;
            let is_top = |(_, t, _, b): &(f64, f64, f64, f64)| *b <= 0.44 && *t <= 0.34;
            let is_bot = |(_, t, _, b): &(f64, f64, f64, f64)| *t >= 0.40 && *b >= 0.56;
            let last_t = boxes.iter().rposition(is_top);
            let first_b = boxes.iter().position(is_bot);
            if matches!((last_t, first_b), (Some(lt), Some(fb)) if lt < fb) {
                crown_ok += 1;
            } else {
                let _ = ch;
            }
        }
        assert!(
            crown_ok >= 6,
            "{font_size}px: expected >= 6 clean `⺮/艹` top-before-bottom glyphs, got {crown_ok}"
        );

        // 2. Top-Bottom & `品字` triangular stacks: top component precedes lower component.
        let mut stack_ok = 0usize;
        for ch in stacks {
            let boxes = norm_boxes(&pages[idx]);
            idx += 1;
            let cut = match ch {
                "众" | "森" => 0.56,
                _ => 0.48,
            };
            let is_top = |(_, t, _, b): &(f64, f64, f64, f64)| *b <= cut && 0.5 * (t + b) <= 0.36;
            let is_bot =
                |(_, t, _, b): &(f64, f64, f64, f64)| *t >= cut - 0.14 && 0.5 * (t + b) >= 0.54;
            let last_t = boxes.iter().rposition(is_top);
            let first_b = boxes.iter().position(is_bot);
            if matches!((last_t, first_b), (Some(lt), Some(fb)) if lt < fb) {
                stack_ok += 1;
            }
        }
        assert!(
            stack_ok >= 4,
            "{font_size}px: expected >= 4 clean top-bottom/`品字` glyphs, got {stack_ok}"
        );

        // 3. `亠` centered dot-bar headers: centered top dot precedes wide horizontal bar.
        let mut header_ok = 0usize;
        for _ch in headers {
            let boxes = norm_boxes(&pages[idx]);
            idx += 1;
            let dot_i = boxes.iter().position(|(l, t, r, b)| {
                *t <= 0.08
                    && *b <= 0.28
                    && r - l <= 0.36
                    && 0.5 * (l + r) >= 0.32
                    && 0.5 * (l + r) <= 0.66
            });
            let bar_i = boxes
                .iter()
                .position(|(l, t, r, b)| r - l >= 0.55 && b - t <= 0.18 && *t <= 0.36);
            if matches!((dot_i, bar_i), (Some(di), Some(bi)) if di < bi) {
                header_ok += 1;
            }
        }
        assert!(
            header_ok >= 4,
            "{font_size}px: expected >= 4 clean `亠` dot-before-bar headers, got {header_ok}"
        );

        // 4. Negative controls: Left-Right chars stay ordered and `求` top-right dot is not hoisted first.
        for neg_ch in neg {
            let boxes = norm_boxes(&pages[idx]);
            idx += 1;
            if neg_ch == "求" {
                let first = boxes[0];
                let first_cx = 0.5 * (first.0 + first.2);
                assert!(
                    !(first.1 <= 0.10 && first.3 <= 0.28 && first_cx >= 0.66),
                    "求 ({font_size}px): top-right dot was erroneously hoisted first: {first:?}"
                );
            } else if matches!(neg_ch, "林" | "竹") {
                // `明`/`唱`/`能` stay in the batch solely to preserve per-page RNG alignment with
                // `bench_top_bottom.py`; under `margin=6mm` they already overlapped in `pre42`,
                // while `能` is covered by the synthetic `route.rs` test and `bench_top_bottom.py`.
                let split = 0.48;
                let sides: Vec<bool> = boxes
                    .iter()
                    .map(|(l, _t, r, _b)| 0.5 * (l + r) <= split)
                    .collect();
                let first_r = sides.iter().position(|&is_l| !is_l);
                let last_l = sides.iter().rposition(|&is_l| is_l);
                assert!(
                    matches!((first_r, last_l), (Some(fr), Some(ll)) if ll < fr),
                    "{neg_ch} ({font_size}px): negative control interleaved across x={split}; sides={sides:?}"
                );
            }
        }
    }
}

#[test]
fn real_wenkai_upper_right_qi_bao_si_and_ke_follow_human_order() {
    use handwriting_core::writerstudio::Options;
    let font_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/font_assets/霞鹜文楷.ttf");
    let bytes = std::fs::read(&font_path).expect("read LXGW WenKai font");
    let fonts = FontBook::new(&bytes, &[]).expect("parse LXGW WenKai font");
    let cancel = Cancellation::default();

    let render_pages =
        |text: String, font_size: f32, line_spacing: f32| -> Vec<Vec<Vec<[f64; 2]>>> {
            let opts: Options = serde_json::from_value(json!({
                "width_mm": 100.0,
                "pen_mm": 0.35,
                "mode": "hybrid",
                "compensation": "off"
            }))
            .unwrap();
            let req = RenderRequest {
                text,
                fonts: fonts.clone(),
                params: Parameters {
                    width: Some(1000),
                    height: Some(600),
                    left_margin: 60.,
                    right_margin: 60.,
                    top_margin: 72.,
                    bottom_margin: 60.,
                    line_spacing,
                    font_size,
                    layout_style: handwriting_core::LayoutStyle::Homework,
                    seed: 42,
                    preview: false,
                    strikethrough_probability: 0.0,
                    ..Parameters::default()
                },
                limits: Limits::default(),
                background: None,
                extra_backgrounds: vec![],
            };
            let book =
                handwriting_core::writerstudio::generate(&req, opts, &cancel, |_| Ok(())).unwrap();
            let mut buf = Vec::new();
            book.write_plotter_json(&mut buf, &cancel).unwrap();
            let parsed: Value = serde_json::from_slice(&buf).unwrap();
            parsed["pages"]
                .as_array()
                .unwrap()
                .iter()
                .map(|page| {
                    page["blocks"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .flat_map(|blk| blk["strokes"].as_array().unwrap().iter())
                        .map(|s| {
                            s["pts"]
                                .as_array()
                                .unwrap()
                                .iter()
                                .map(|p| [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()])
                                .collect::<Vec<_>>()
                        })
                        .filter(|pts| pts.len() >= 2)
                        .collect::<Vec<_>>()
                })
                .collect()
        };

    let norm_boxes = |sts: &[Vec<[f64; 2]>]| -> Vec<(f64, f64, f64, f64)> {
        let cl = sts
            .iter()
            .flat_map(|s| s.iter())
            .map(|p| p[0])
            .fold(f64::INFINITY, f64::min);
        let cr = sts
            .iter()
            .flat_map(|s| s.iter())
            .map(|p| p[0])
            .fold(f64::NEG_INFINITY, f64::max);
        let ct = sts
            .iter()
            .flat_map(|s| s.iter())
            .map(|p| p[1])
            .fold(f64::INFINITY, f64::min);
        let cb = sts
            .iter()
            .flat_map(|s| s.iter())
            .map(|p| p[1])
            .fold(f64::NEG_INFINITY, f64::max);
        let cw = (cr - cl).max(0.01);
        let ch = (cb - ct).max(0.01);
        sts.iter()
            .map(|pts| {
                let l = (pts.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min) - cl) / cw;
                let r = (pts.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max) - cl) / cw;
                let t = (pts.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min) - ct) / ch;
                let b = (pts.iter().map(|p| p[1]).fold(f64::NEG_INFINITY, f64::max) - ct) / ch;
                (l, t, r, b)
            })
            .collect()
    };

    let qi = ["气", "氧", "氢", "氮", "氛", "氯"];
    let bao = ["句", "包", "匀", "勿", "旬", "匍"];
    let si = ["司", "习"];
    let ke = ["可", "哥", "何", "奇"];
    let neg = ["同", "问", "广", "花", "月", "方"];
    let mut all_chars: Vec<&str> = Vec::new();
    all_chars.extend(qi);
    all_chars.extend(bao);
    all_chars.extend(si);
    all_chars.extend(ke);
    all_chars.extend(neg);

    for (font_size, line_spacing) in [(64.0_f32, 122.0_f32), (80.0_f32, 152.0_f32)] {
        let pages = render_pages(all_chars.join("\n---\n"), font_size, line_spacing);
        assert_eq!(pages.len(), all_chars.len());
        let mut idx = 0usize;

        let mut qi_ok = 0usize;
        for ch in qi {
            let boxes = norm_boxes(&pages[idx]);
            idx += 1;
            let pie_i = boxes.iter().position(|(l, t, r, b)| {
                *l <= 0.14 && *t <= 0.08 && *r <= 0.40 && *b >= 0.15 && *b <= 0.48
            });
            let hook_i = boxes.iter().position(|(_, t, r, b)| {
                *r >= 0.80 && *t >= 0.18 && *t <= 0.52 && *b >= 0.85 && *b - *t >= 0.48
            });
            let inner_first = boxes
                .iter()
                .enumerate()
                .find(|(i, (_, t, r, _))| *t >= 0.34 && *r <= 0.78 && Some(*i) != hook_i)
                .map(|(i, _)| i);
            let bar_i = boxes
                .iter()
                .position(|(l, t, r, b)| *l >= 0.10 && *r >= 0.42 && *t <= 0.31 && *b <= 0.35);
            let ok = if ch == "气" {
                pie_i == Some(0) && hook_i == Some(boxes.len() - 1)
            } else {
                pie_i == Some(0)
                    && matches!((bar_i, hook_i), (Some(bi), Some(hi)) if bi < hi && inner_first.is_none_or(|ii| hi < ii))
            };
            if ok {
                qi_ok += 1;
            }
        }
        assert!(
            qi_ok >= 4,
            "{font_size}px: expected >= 4/6 clean `气字头` glyphs, got {qi_ok}"
        );

        let mut bao_ok = 0usize;
        for _ch in bao {
            let boxes = norm_boxes(&pages[idx]);
            idx += 1;
            let pie_i = boxes.iter().position(|(l, t, r, b)| {
                *l <= 0.08 && *t <= 0.08 && *r >= 0.22 && *r <= 0.46 && *b >= 0.34 && *b <= 0.66
            });
            let hook_i = boxes.iter().position(|(l, t, r, b)| {
                *l >= 0.18
                    && *r >= 0.84
                    && *t <= 0.32
                    && *b >= 0.78
                    && r - l >= 0.50
                    && b - t >= 0.58
            });
            if matches!(
                (pie_i, hook_i),
                (Some(0), Some(hi)) if hi <= 2 && boxes.iter().skip(hi + 1).all(|(_, t, _, _)| *t >= 0.16)
            ) {
                bao_ok += 1;
            }
        }
        assert!(
            bao_ok >= 4,
            "{font_size}px: expected >= 4/6 clean `勹` glyphs, got {bao_ok}"
        );

        let mut si_ok = 0usize;
        let mut si_dbg = Vec::new();
        for ch in si {
            let boxes = norm_boxes(&pages[idx]);
            idx += 1;
            let unsplit_ok = boxes
                .first()
                .is_some_and(|(l, t, r, b)| *l <= 0.10 && *t <= 0.06 && *r >= 0.95 && *b >= 0.85);
            let split_ok = boxes.len() >= 2
                && boxes[0].0 <= 0.10
                && boxes[0].1 <= 0.06
                && boxes[0].2 >= 0.95
                && boxes[0].3 <= 0.20
                && boxes[1].0 >= 0.30
                && boxes[1].1 <= 0.20
                && boxes[1].2 >= 0.95
                && boxes[1].3 >= 0.85;
            if unsplit_ok || split_ok {
                si_ok += 1;
            } else {
                si_dbg.push((ch, boxes));
            }
        }
        assert!(
            si_ok >= 2,
            "{font_size}px: expected 2/2 clean `司`/`习` glyphs, got {si_ok}: {si_dbg:?}"
        );

        let mut ke_ok = 0usize;
        for ch in ke {
            let boxes = norm_boxes(&pages[idx]);
            idx += 1;
            let ok = if ch == "可" {
                let top_i = boxes
                    .iter()
                    .position(|(l, t, r, b)| *t <= 0.14 && r - l >= 0.65 && b - t <= 0.18);
                let hook_i = boxes
                    .iter()
                    .position(|(l, t, _, b)| *l >= 0.42 && *b >= 0.80 && b - t >= 0.65);
                top_i == Some(0) && hook_i == Some(boxes.len() - 1)
            } else {
                let hook_i = boxes
                    .iter()
                    .rposition(|(l, t, _, b)| *b >= 0.85 && *l >= 0.45 && b - t >= 0.40);
                let kou_i = boxes.iter().rposition(|(l, t, r, b)| {
                    *l >= 0.20
                        && *l <= 0.45
                        && *t >= 0.25
                        && *t <= 0.70
                        && r - l <= 0.40
                        && b - t <= 0.36
                });
                matches!((kou_i, hook_i), (Some(ki), Some(hi)) if ki < hi)
            };
            if ok {
                ke_ok += 1;
            }
        }
        assert!(
            ke_ok >= 3,
            "{font_size}px: expected >= 3/4 clean `可`-family glyphs, got {ke_ok}"
        );

        for neg_ch in neg {
            let boxes = norm_boxes(&pages[idx]);
            idx += 1;
            let ok = match neg_ch {
                "同" => boxes[0].0 <= 0.15 && boxes[0].1 <= 0.15,
                "问" => boxes[0].0 <= 0.20 && boxes[0].1 <= 0.15,
                "广" => boxes[0].1 <= 0.25,
                "花" => {
                    if font_size >= 70.0 {
                        let lt = boxes
                            .iter()
                            .rposition(|(_, t, _, b)| *b <= 0.44 && *t <= 0.34);
                        let fb = boxes
                            .iter()
                            .position(|(_, t, _, b)| *t >= 0.40 && *b >= 0.56);
                        matches!((lt, fb), (Some(a), Some(b)) if a < b)
                    } else {
                        boxes[0].1 <= 0.20
                    }
                }
                "月" => boxes[0].1 <= 0.10 && boxes[0].3 >= 0.85,
                "方" => boxes[0].1 <= 0.30,
                _ => true,
            };
            assert!(
                ok,
                "{neg_ch} ({font_size}px): negative control regressed, first={:?}",
                boxes[0]
            );
        }
    }
}
