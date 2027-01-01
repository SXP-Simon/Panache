use handwriting_core::{Cancellation, writerstudio::trace};
use image::{Rgba, RgbaImage};
use serde_json::{Value, json};

fn page(ink: &RgbaImage) -> Value {
    let mut out = Vec::new();
    trace(ink, ink.width() as f64, &Cancellation::default())
        .unwrap()
        .write(&mut out)
        .unwrap();
    serde_json::from_slice(&out).unwrap()
}

const PEN: Rgba<u8> = Rgba([28, 40, 68, 160]);

#[test]
fn preserves_margins_dots_lifts_and_page_axes() {
    let mut ink = RgbaImage::new(148, 210);
    for x in 11..31 {
        ink.put_pixel(x, 17, PEN);
    }
    ink.put_pixel(0, 209, PEN);
    let result = page(&ink);
    assert_eq!(result, page(&ink));
    assert_eq!(result["format"], "writerstudio-project");
    assert_eq!(result["version"], 1);
    assert!(result.get("machine").is_none());
    assert_eq!(
        result["doc"]["page"],
        json!({"width":148.0,"height":210.0,"margin":0})
    );
    let obj = &result["doc"]["objects"][0];
    assert_eq!(obj["source"]["kind"], "static");
    let lines = obj["strokes"].as_array().unwrap();
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0]["pts"], json!([[11.5, 192.5], [30.5, 192.5]]));
    assert_eq!(lines[1]["pts"], json!([[0.25, 0.5], [0.75, 0.5]]));
}

#[test]
fn crossings_stay_connected_without_diagonal_shortcuts() {
    let mut ink = RgbaImage::new(24, 24);
    for i in 3..20 {
        ink.put_pixel(i, 11, PEN);
        ink.put_pixel(11, i, PEN);
    }
    let data = page(&ink);
    let strokes = data["doc"]["objects"][0]["strokes"].as_array().unwrap();
    assert_eq!(strokes.len(), 2);
    for s in strokes {
        assert_eq!(s["pts"][1], json!([11.5, 12.5]));
    }
}

#[test]
fn a_thick_ring_has_one_closed_centerline_instead_of_two_outlines() {
    let ink = RgbaImage::from_fn(80, 80, |x, y| {
        if (18.0..=24.).contains(&(x as f32 - 40.).hypot(y as f32 - 40.)) {
            PEN
        } else {
            Rgba([0; 4])
        }
    });
    let data = page(&ink);
    let strokes = data["doc"]["objects"][0]["strokes"].as_array().unwrap();
    assert_eq!(strokes.len(), 1);
    let pts = strokes[0]["pts"].as_array().unwrap();
    assert_eq!(pts.first(), pts.last());
    assert!(pts.len() > 8 && pts.len() < 70);
}

#[test]
fn refuses_empty_opaque_invalid_or_cancelled_pages() {
    let mut ink = RgbaImage::new(100, 100);
    let token = Cancellation::default();
    assert!(trace(&ink, 100., &token).is_err());
    ink.put_pixel(5, 5, PEN);
    for w in [f64::NAN, -1., 1001.] {
        assert!(trace(&ink, w, &token).is_err());
    }
    assert!(trace(&RgbaImage::from_pixel(20, 20, PEN), 150., &token).is_err());
    token.cancel();
    assert_eq!(trace(&ink, 148., &token).err().unwrap().code, "cancelled");
}

fn with_pen(
    ink: &RgbaImage,
    diameter_mm: f64,
    compensation: handwriting_core::writerstudio::Compensation,
) -> (usize, Value) {
    use handwriting_core::writerstudio::{Pen, trace_with_pen};
    let project = trace_with_pen(
        ink,
        ink.width() as f64 * 0.1,
        Pen {
            diameter_mm,
            compensation,
        },
        &Cancellation::default(),
    )
    .unwrap();
    let mut bytes = Vec::new();
    project.write(&mut bytes).unwrap();
    let data: Value = serde_json::from_slice(&bytes).unwrap();
    (
        project.extra_strokes(),
        data["doc"]["objects"][0]["strokes"].clone(),
    )
}

#[test]
fn passes_stay_in_wide_ink_and_leave_the_skeleton_untouched() {
    use handwriting_core::writerstudio::Compensation::*;
    let ink = RgbaImage::from_fn(200, 140, |x, y| {
        if (20..180).contains(&x) && ((20..30).contains(&y) || y == 36) || (x == 5 && y == 5) {
            PEN
        } else {
            Rgba([0; 4])
        }
    });
    let (n, base) = with_pen(&ink, 0.35, Off);
    assert_eq!(n, 0);
    assert_eq!(with_pen(&ink, 1.4, Full), (0, base.clone()));
    let mut max = 0.;
    for mode in [Light, Full] {
        let (n, paths) = with_pen(&ink, 0.35, mode);
        assert_eq!(n, 2);
        let mut extras = paths.as_array().unwrap().clone();
        for original in base.as_array().unwrap() {
            let index = extras.iter().position(|s| s == original).unwrap();
            extras.remove(index);
        }
        assert_eq!(extras.len(), n);
        let mut span: f64 = 0.;
        for line in &extras {
            for p in line["pts"].as_array().unwrap() {
                let y = p[1].as_f64().unwrap();
                assert!((11.17..=11.83).contains(&y));
                span = span.max((y - 11.5).abs());
            }
        }
        assert!(span > max);
        max = span;
        assert_eq!((n, paths), with_pen(&ink, 0.35, mode));
    }
}

#[test]
fn invalid_pen_and_isolated_dots_are_never_retraced() {
    use handwriting_core::writerstudio::{Compensation::Full, Pen};
    for width in [0., -1., 2.01, f64::NAN, f64::INFINITY] {
        assert!(
            Pen {
                diameter_mm: width,
                compensation: Full
            }
            .validate()
            .is_err()
        );
    }
    let mut ink = RgbaImage::new(200, 140);
    ink.put_pixel(50, 98, PEN);
    assert_eq!(with_pen(&ink, 0.1, Full).0, 0);
}

#[test]
fn scattered_strokes_are_written_in_neighbourhoods_without_reversing_or_joining() {
    use handwriting_core::writerstudio::Compensation::Off;
    let mut ink = RgbaImage::new(1000, 200);
    for row in 0..4 {
        for col in 0..8 {
            for y in 0..=6 {
                ink.put_pixel(30 + col * 120 + row * 4, 25 + row * 10 + y, PEN);
            }
        }
    }
    let (_, paths) = with_pen(&ink, 0.35, Off);
    let paths = paths.as_array().unwrap();
    assert_eq!(paths.len(), 32);
    let mut end: Option<(f64, f64)> = None;
    let mut air = 0.;
    let mut starts = Vec::new();
    for line in paths {
        let pts = line["pts"].as_array().unwrap();
        assert_eq!(pts.len(), 2);
        let x = pts[0][0].as_f64().unwrap();
        let y = pts[0][1].as_f64().unwrap();
        let bottom = pts[1][1].as_f64().unwrap();
        assert_eq!(pts[1][0], pts[0][0]);
        assert!((y - bottom - 0.6).abs() < 1e-6);
        if let Some((u, v)) = end {
            air += (x - u).hypot(y - v);
        }
        starts.push((
            (10. * x - 0.5).round() as u32,
            (10. * (20. - y) - 0.5).round() as u32,
        ));
        end = Some((x, bottom));
    }
    starts.sort_unstable();
    let expected: Vec<_> = (0..8)
        .flat_map(|c| (0..4).map(move |r| (30 + c * 120 + r * 4, 25 + r * 10)))
        .collect();
    assert_eq!(starts, expected);
    // A row-by-row scan would travel over 580 mm between these 32 marks.
    assert!(air < 135., "{air}");
}

#[test]
fn pressure_mode_exports_per_point_widths_without_extra_strokes_or_crossing_bulges() {
    use handwriting_core::writerstudio::{Compensation::*, Pen, trace_with_pen};
    let ink = RgbaImage::from_fn(240, 140, |x, y| {
        // 上方一条宽横笔（宽 10 px ≈ 1.0 mm），下方一条细横笔（宽 3 px ≈ 0.3 mm）
        let thick = (20..180).contains(&x) && (20..30).contains(&y);
        let thin = (20..180).contains(&x) && (60..63).contains(&y);
        // 右侧一个十字交叉（各宽 5 px ≈ 0.5 mm），校验防鼓包抑制
        let cross_h = (195..225).contains(&x) && (95..100).contains(&y);
        let cross_v = (208..213).contains(&x) && (80..115).contains(&y);
        if thick || thin || cross_h || cross_v {
            PEN
        } else {
            Rgba([0; 4])
        }
    });

    // 关闭与传统补线模式绝不输出 widths 字段，保持向后兼容
    for legacy in [Off, Light, Full] {
        let (_, paths) = with_pen(&ink, 0.35, legacy);
        let arr = paths.as_array().unwrap();
        assert!(!arr.is_empty(), "expected non-empty paths for {legacy:?}");
        for s in arr {
            assert!(s.get("widths").is_none());
        }
    }

    // pressure 模式不增加额外补线，且按真实粗细导出等长逐点 widths
    let project = trace_with_pen(
        &ink,
        24.0,
        Pen {
            diameter_mm: 0.35,
            compensation: Pressure,
        },
        &Cancellation::default(),
    )
    .unwrap();
    assert_eq!(project.extra_strokes(), 0);
    let mut bytes = Vec::new();
    project.write(&mut bytes).unwrap();
    let data: Value = serde_json::from_slice(&bytes).unwrap();
    let strokes = data["doc"]["objects"][0]["strokes"].as_array().unwrap();
    assert!(!strokes.is_empty());

    let mut thick_ws = Vec::new();
    let mut thin_ws = Vec::new();
    let mut cross_ws = Vec::new();
    for s in strokes {
        let pts = s["pts"].as_array().unwrap();
        let ws = s["widths"].as_array().expect("centerline must have widths");
        assert_eq!(ws.len(), pts.len());
        let avg_y = pts.iter().map(|p| p[1].as_f64().unwrap()).sum::<f64>() / pts.len() as f64;
        for w in ws {
            let v = w.as_f64().unwrap();
            assert!(
                v.is_finite() && (0.05..=10.0).contains(&v),
                "width out of range: {v}"
            );
            assert_eq!(v, (v * 10000.).round() / 10000.);
        }
        // Y 轴向上：height=14.0 mm
        if avg_y > 10.5 {
            thick_ws.extend(ws.iter().map(|w| w.as_f64().unwrap()));
        } else if avg_y > 7.0 {
            thin_ws.extend(ws.iter().map(|w| w.as_f64().unwrap()));
        } else {
            cross_ws.extend(ws.iter().map(|w| w.as_f64().unwrap()));
        }
    }
    assert!(
        !thick_ws.is_empty() && !thin_ws.is_empty() && !cross_ws.is_empty(),
        "expected non-empty width groups: thick={}, thin={}, cross={}",
        thick_ws.len(),
        thin_ws.len(),
        cross_ws.len()
    );
    let mean = |xs: &[f64]| xs.iter().sum::<f64>() / xs.len() as f64;
    let m_thick = mean(&thick_ws);
    let m_thin = mean(&thin_ws);
    assert!(m_thick > m_thin * 2.0, "thick={m_thick} vs thin={m_thin}");
    assert!(
        cross_ws.iter().all(|&w| w < 1.2),
        "crossing bulge not suppressed: {cross_ws:?}"
    );
}

#[test]
fn pressure_mode_supports_faint_ink_closed_loops_and_width_driven_gcode() {
    use handwriting_core::{
        FontBook, Limits, Parameters, RenderRequest,
        writerstudio::{
            Compensation::{Off, Pressure},
            GcodeConfig, Options, Pen, PenLift, trace_with_pen,
        },
    };
    // 1. 同页含深墨（alpha=255）与淡墨（alpha=90）：淡墨宽/细横笔仍须保留明显宽度差异。
    let ink = RgbaImage::from_fn(240, 140, |x, y| {
        let dark_anchor = (20..180).contains(&x) && (16..22).contains(&y);
        let faint_thick = (20..180).contains(&x) && (46..56).contains(&y);
        let faint_thin = (20..180).contains(&x) && (86..89).contains(&y);
        if dark_anchor {
            PEN
        } else if faint_thick || faint_thin {
            Rgba([0, 0, 0, 90])
        } else {
            Rgba([0; 4])
        }
    });
    let faint_proj = trace_with_pen(
        &ink,
        24.0,
        Pen {
            diameter_mm: 0.35,
            compensation: Pressure,
        },
        &Cancellation::default(),
    )
    .unwrap();
    let mut faint_thick_ws = Vec::new();
    let mut faint_thin_ws = Vec::new();
    let mut raw_buf = Vec::new();
    faint_proj.write(&mut raw_buf).unwrap();
    let data: Value = serde_json::from_slice(&raw_buf).unwrap();
    for s in data["doc"]["objects"][0]["strokes"].as_array().unwrap() {
        let pts = s["pts"].as_array().unwrap();
        let ws = s["widths"].as_array().unwrap();
        let avg_y = pts.iter().map(|p| p[1].as_f64().unwrap()).sum::<f64>() / pts.len() as f64;
        if (7.5..10.5).contains(&avg_y) {
            faint_thick_ws.extend(ws.iter().map(|v| v.as_f64().unwrap()));
        } else if avg_y < 7.0 {
            faint_thin_ws.extend(ws.iter().map(|v| v.as_f64().unwrap()));
        }
    }
    assert!(
        !faint_thick_ws.is_empty() && !faint_thin_ws.is_empty(),
        "expected faint strokes"
    );
    let mean = |xs: &[f64]| xs.iter().sum::<f64>() / xs.len() as f64;
    assert!(
        mean(&faint_thick_ws) > mean(&faint_thin_ws) * 2.0,
        "faint ink collapsed: thick={} thin={}",
        mean(&faint_thick_ws),
        mean(&faint_thin_ws)
    );

    // 2. 闭环笔画（0/o）首尾接缝处宽度须严格一致，避免 Z 轴阶跃。
    let loop_ink = RgbaImage::from_fn(140, 140, |x, y| {
        let dx = x as f64 - 70.0;
        let dy = y as f64 - 70.0;
        let r = dx.hypot(dy);
        let half_w = 2.0 + 3.0 * (0.5 + 0.5 * (dx / 40.0));
        if (r - 40.0).abs() <= half_w {
            PEN
        } else {
            Rgba([0; 4])
        }
    });
    let loop_proj = trace_with_pen(
        &loop_ink,
        14.0,
        Pen {
            diameter_mm: 0.35,
            compensation: Pressure,
        },
        &Cancellation::default(),
    )
    .unwrap();
    let mut loop_buf = Vec::new();
    loop_proj.write(&mut loop_buf).unwrap();
    let loop_data: Value = serde_json::from_slice(&loop_buf).unwrap();
    let mut saw_closed = false;
    for s in loop_data["doc"]["objects"][0]["strokes"]
        .as_array()
        .unwrap()
    {
        let pts = s["pts"].as_array().unwrap();
        let ws = s["widths"].as_array().unwrap();
        let p0 = [pts[0][0].as_f64().unwrap(), pts[0][1].as_f64().unwrap()];
        let pn = [
            pts.last().unwrap()[0].as_f64().unwrap(),
            pts.last().unwrap()[1].as_f64().unwrap(),
        ];
        if pts.len() >= 4 && (p0[0] - pn[0]).hypot(p0[1] - pn[1]) <= 1e-3 {
            saw_closed = true;
            assert_eq!(ws.first(), ws.last(), "closed loop seam widths must match");
        }
    }
    assert!(saw_closed, "expected at least one closed loop stroke");

    // 3. 离线 G-code 动态 Z 压感：pressure 模式使用实测 widths（原生线条保持基准 pen_down_mm，
    //    十字交叉抑制额外猛压），而 off 模式保持原有 pressure 路径。
    let cross_ink = RgbaImage::from_fn(220, 120, |x, y| {
        let ch = (20..180).contains(&x) && (55..61).contains(&y);
        let cv = (97..103).contains(&x) && (20..100).contains(&y);
        if ch || cv { PEN } else { Rgba([0; 4]) }
    });
    let p_press = trace_with_pen(
        &cross_ink,
        22.0,
        Pen {
            diameter_mm: 0.35,
            compensation: Pressure,
        },
        &Cancellation::default(),
    )
    .unwrap();
    let p_off = trace_with_pen(
        &cross_ink,
        22.0,
        Pen {
            diameter_mm: 0.35,
            compensation: Off,
        },
        &Cancellation::default(),
    )
    .unwrap();
    let z_cfg = GcodeConfig {
        lift: PenLift::ZAxis {
            pen_up_mm: 3.0,
            pen_down_mm: 0.0,
            z_feed_mm_min: 600.0,
            z_pressure_mm: 0.6,
            taper_mm: 0.0,
        },
        ..GcodeConfig::default()
    };
    let mut g_press = Vec::new();
    let mut g_off = Vec::new();
    p_press.write_gcode(0.35, &z_cfg, &mut g_press).unwrap();
    p_off.write_gcode(0.35, &z_cfg, &mut g_off).unwrap();
    assert_ne!(
        g_press, g_off,
        "pressure mode G-code should derive Z from widths instead of legacy pressure"
    );

    // 真实混排表格（Native）与手写文字（Centerline）：确认 Native 保持基准 Z0，Centerline 随宽度下压。
    let font_dir =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/font_assets");
    let primary = std::fs::read(font_dir.join("李国夫手写体.ttf")).unwrap();
    let fallback = std::fs::read(font_dir.join("霞鹜文楷.ttf")).unwrap();
    let req = RenderRequest {
        text: "一\n\n⟦ a | b ; ── ; 1 | 2 ⟧".into(),
        fonts: FontBook::new(&primary, &[fallback]).unwrap(),
        params: Parameters {
            width: Some(1480),
            height: Some(1000),
            font_size: 64.0,
            line_spacing: 110.0,
            seed: 42,
            preview: false,
            ..Parameters::default()
        },
        limits: Limits::default(),
        background: None,
        extra_backgrounds: vec![],
    };
    let book = handwriting_core::writerstudio::generate(
        &req,
        serde_json::from_value::<Options>(serde_json::json!({
            "width_mm": 148.0,
            "pen_mm": 0.35,
            "mode": "hybrid",
            "compensation": "pressure",
            "page": 1
        }))
        .unwrap(),
        &Cancellation::default(),
        |_| Ok(()),
    )
    .unwrap();
    let mut mixed_g = Vec::new();
    book.pages()[0]
        .write_gcode(0.35, &z_cfg, &mut mixed_g)
        .unwrap();
    let g_txt = String::from_utf8(mixed_g).unwrap();
    assert!(
        g_txt.contains("G1 Z0 F600"),
        "expected Native strokes on pressure page to plunge only to nominal Z0"
    );
    assert!(
        g_txt.contains("G1 Z-0."),
        "expected Centerline strokes with widths to modulate Z below Z0"
    );
}

#[test]
fn tilted_bars_and_rising_flicks_follow_human_direction_while_pie_stays_down_left() {
    use handwriting_core::writerstudio::Compensation::Full;
    // Draw a thick segment with linearly varying radius from p0 to p1.
    let draw_taper = |img: &mut RgbaImage, p0: (f64, f64), p1: (f64, f64), r0: f64, r1: f64| {
        let steps = 160;
        for s in 0..=steps {
            let t = s as f64 / steps as f64;
            let cx = p0.0 + (p1.0 - p0.0) * t;
            let cy = p0.1 + (p1.1 - p0.1) * t;
            let r = r0 + (r1 - r0) * t;
            let ri = r.ceil() as i32 + 1;
            for dy in -ri..=ri {
                for dx in -ri..=ri {
                    let dist = (dx as f64).hypot(dy as f64);
                    if dist <= r {
                        let px = (cx.round() as i32 + dx) as u32;
                        let py = (cy.round() as i32 + dy) as u32;
                        if px < img.width() && py < img.height() {
                            img.put_pixel(px, py, Rgba([20, 30, 50, 230]));
                        }
                    }
                }
            }
        }
    };

    // 1. Upward-slanting horizontal bars (扛肩横, 4° and 12°) must trace left-to-right.
    let mut bars = RgbaImage::new(260, 120);
    draw_taper(&mut bars, (20., 40.), (140., 32.), 4.2, 4.2); // ~3.8°
    draw_taper(&mut bars, (20., 95.), (140., 70.), 4.2, 4.2); // ~11.8°
    let (_, paths) = with_pen(&bars, 0.35, Full);
    let paths = paths.as_array().unwrap();
    assert!(paths.len() >= 2);
    for stroke in paths {
        let pts = stroke["pts"].as_array().unwrap();
        let x0 = pts.first().unwrap()[0].as_f64().unwrap();
        let x1 = pts.last().unwrap()[0].as_f64().unwrap();
        assert!(x1 > x0, "tilted bar or compensation reversed: {x0} -> {x1}");
    }

    // 2. Flat tapered pie (平撇, ~12°, heavy top-right -> sharp bottom-left) stays right-to-left.
    let mut pie = RgbaImage::new(220, 120);
    draw_taper(&mut pie, (160., 36.), (40., 62.), 5.5, 1.0);
    let (_, pie_paths) = with_pen(
        &pie,
        0.35,
        handwriting_core::writerstudio::Compensation::Off,
    );
    let pie_pts = pie_paths[0]["pts"].as_array().unwrap();
    assert!(
        pie_pts.first().unwrap()[0].as_f64().unwrap()
            > pie_pts.last().unwrap()[0].as_f64().unwrap(),
        "flat tapered pie should start at top-right: {pie_pts:?}"
    );

    // 3. Slanted tapered pie (~25°, heavy top-right -> sharp bottom-left) stays right-to-left.
    let mut slant_pie = RgbaImage::new(220, 140);
    draw_taper(&mut slant_pie, (150., 28.), (50., 76.), 5.5, 1.0);
    let (_, sp_paths) = with_pen(
        &slant_pie,
        0.35,
        handwriting_core::writerstudio::Compensation::Off,
    );
    let sp_pts = sp_paths[0]["pts"].as_array().unwrap();
    assert!(
        sp_pts.first().unwrap()[0].as_f64().unwrap() > sp_pts.last().unwrap()[0].as_f64().unwrap(),
        "slanted pie should start at top-right: {sp_pts:?}"
    );

    // 4. Rising flick (提画 ㇀, ~28°, heavy bottom-left -> sharp top-right) reverses left-to-right.
    let mut ti = RgbaImage::new(220, 140);
    draw_taper(&mut ti, (50., 80.), (150., 28.), 5.5, 1.0);
    let (_, ti_paths) = with_pen(&ti, 0.35, handwriting_core::writerstudio::Compensation::Off);
    let ti_pts = ti_paths[0]["pts"].as_array().unwrap();
    assert!(
        ti_pts.first().unwrap()[0].as_f64().unwrap() < ti_pts.last().unwrap()[0].as_f64().unwrap(),
        "rising flick should start at bottom-left: {ti_pts:?}"
    );
}

#[test]
fn closed_loop_sweeps_counter_clockwise_from_eleven_oclock() {
    let ink = RgbaImage::from_fn(80, 80, |x, y| {
        if (18.0..=24.).contains(&(x as f32 - 40.).hypot(y as f32 - 40.)) {
            PEN
        } else {
            Rgba([0; 4])
        }
    });
    let data = page(&ink);
    let pts = data["doc"]["objects"][0]["strokes"][0]["pts"]
        .as_array()
        .unwrap();
    assert_eq!(pts.first(), pts.last());
    let ring: Vec<[f64; 2]> = pts[..pts.len() - 1]
        .iter()
        .map(|p| [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()])
        .collect();
    // Positive signed area in WriterStudio Y-up coordinates means counter-clockwise.
    let area2: f64 = (0..ring.len())
        .map(|k| {
            let a = ring[k];
            let b = ring[(k + 1) % ring.len()];
            a[0] * b[1] - b[0] * a[1]
        })
        .sum();
    assert!(area2 > 0.0, "expected CCW loop, got area2={area2}");
    let cx = ring.iter().map(|p| p[0]).sum::<f64>() / ring.len() as f64;
    let cy = ring.iter().map(|p| p[1]).sum::<f64>() / ring.len() as f64;
    assert!(
        ring[0][0] <= cx && ring[0][1] >= cy,
        "expected 11-o'clock entry in top-left quadrant, got {:?} vs center ({cx}, {cy})",
        ring[0]
    );
}

#[test]
fn open_ring_sweeps_counter_clockwise() {
    // Draw a ring with a small brush-lift gap near 12 o'clock (like real handwriting '0'/'o').
    let ink = RgbaImage::from_fn(90, 90, |x, y| {
        let dx = x as f32 - 45.;
        let dy = y as f32 - 45.;
        let r = dx.hypot(dy);
        let angle = dy.atan2(dx); // -PI/2 is 12 o'clock
        let in_gap = (angle + std::f32::consts::FRAC_PI_2).abs() < 0.16;
        if (18.0..=23.).contains(&r) && !in_gap {
            PEN
        } else {
            Rgba([0; 4])
        }
    });
    let data = page(&ink);
    let pts = data["doc"]["objects"][0]["strokes"][0]["pts"]
        .as_array()
        .unwrap();
    let p: Vec<[f64; 2]> = pts
        .iter()
        .map(|pt| [pt[0].as_f64().unwrap(), pt[1].as_f64().unwrap()])
        .collect();
    let cx = p.iter().map(|pt| pt[0]).sum::<f64>() / p.len() as f64;
    let cy = p.iter().map(|pt| pt[1]).sum::<f64>() / p.len() as f64;
    let area2: f64 = p
        .windows(2)
        .map(|w| (w[0][0] - cx) * (w[1][1] - cy) - (w[1][0] - cx) * (w[0][1] - cy))
        .sum();
    assert!(area2 > 0.0, "expected CCW open ring, got area2={area2}");
}

#[test]
fn prune_spurs_removes_junction_barbs_while_keeping_dots() {
    let mut ink = RgbaImage::new(40, 40);
    // Horizontal bar with a 1-px barb sticking off its midpoint, plus an isolated dot.
    for x in 6..=32 {
        ink.put_pixel(x, 20, PEN);
    }
    ink.put_pixel(19, 19, PEN);
    ink.put_pixel(8, 8, PEN);
    // Scale = 1 mm/px -> max_spur_px = 1.0 removes the 1-px junction barb, leaves bar & dot.
    let data = page(&ink);
    let strokes = data["doc"]["objects"][0]["strokes"].as_array().unwrap();
    assert_eq!(strokes.len(), 2, "expected bar + isolated dot: {strokes:?}");
}

#[test]
fn rect_box_decomposes_into_three_human_strokes_while_circle_stays_one_loop() {
    // 1. Axis-aligned thin rectangle (like 汉字 `口`) at 0.1 mm/px: 40x40 px = 4.0x4.0 mm
    //    on a 120x120 px (12x12 mm) sheet to satisfy the 10 mm minimum sheet size.
    let mut rect_img = RgbaImage::new(120, 120);
    for t in 40..=80 {
        rect_img.put_pixel(t, 40, PEN);
        rect_img.put_pixel(t, 80, PEN);
        rect_img.put_pixel(40, t, PEN);
        rect_img.put_pixel(80, t, PEN);
    }
    let (_, paths) = with_pen(
        &rect_img,
        0.35,
        handwriting_core::writerstudio::Compensation::Off,
    );
    let paths = paths.as_array().unwrap();
    assert_eq!(paths.len(), 3, "expected 3 strokes for rect box: {paths:?}");
    let p0 = paths[0]["pts"].as_array().unwrap();
    let p1 = paths[1]["pts"].as_array().unwrap();
    let p2 = paths[2]["pts"].as_array().unwrap();
    // 1. Left vertical top->bottom.
    assert!(
        p0.first().unwrap()[1].as_f64().unwrap() > p0.last().unwrap()[1].as_f64().unwrap(),
        "left vertical should go top->bottom: {p0:?}"
    );
    // 2. Top-right fold starts near top-left and ends near bottom-right.
    assert!(
        p1.first().unwrap()[0].as_f64().unwrap() < p1.last().unwrap()[0].as_f64().unwrap()
            && p1.first().unwrap()[1].as_f64().unwrap() > p1.last().unwrap()[1].as_f64().unwrap(),
        "top-right fold should run TL->TR->BR: {p1:?}"
    );
    // 3. Bottom closing bar runs left->right.
    assert!(
        p2.first().unwrap()[0].as_f64().unwrap() < p2.last().unwrap()[0].as_f64().unwrap(),
        "bottom closing bar should run left->right: {p2:?}"
    );

    // 2. Circle of comparable size remains a single closed loop.
    let circle_img = RgbaImage::from_fn(120, 120, |x, y| {
        if (18.0..=23.).contains(&(x as f32 - 60.).hypot(y as f32 - 60.)) {
            PEN
        } else {
            Rgba([0; 4])
        }
    });
    let (_, circle_paths) = with_pen(
        &circle_img,
        0.35,
        handwriting_core::writerstudio::Compensation::Off,
    );
    let circle_paths = circle_paths.as_array().unwrap();
    assert_eq!(circle_paths.len(), 1);
    let pts = circle_paths[0]["pts"].as_array().unwrap();
    assert_eq!(pts.first(), pts.last());
}

#[test]
fn internal_vertical_stem_traced_upward_reverses_top_to_bottom() {
    // 120x120 px (12x12 mm) frame containing an internal vertical divider (like `由`/`日`
    // rotated), where junction traversal leaves vertical strokes eligible to start low.
    let mut ink = RgbaImage::new(120, 120);
    for t in 35..=85 {
        ink.put_pixel(t, 40, PEN);
        ink.put_pixel(t, 80, PEN);
    }
    for y in 40..=80 {
        ink.put_pixel(35, y, PEN);
        ink.put_pixel(60, y, PEN);
        ink.put_pixel(85, y, PEN);
    }
    let (_, paths) = with_pen(
        &ink,
        0.35,
        handwriting_core::writerstudio::Compensation::Off,
    );
    let paths = paths.as_array().unwrap();
    let verticals: Vec<_> = paths
        .iter()
        .filter(|s| {
            let pts = s["pts"].as_array().unwrap();
            let dx = (pts.last().unwrap()[0].as_f64().unwrap()
                - pts.first().unwrap()[0].as_f64().unwrap())
            .abs();
            let dy = (pts.last().unwrap()[1].as_f64().unwrap()
                - pts.first().unwrap()[1].as_f64().unwrap())
            .abs();
            dy > 2.0 && dx < 0.5
        })
        .collect();
    assert!(!verticals.is_empty(), "expected vertical stems: {paths:?}");
    for vert in verticals {
        let pts = vert["pts"].as_array().unwrap();
        assert!(
            pts.first().unwrap()[1].as_f64().unwrap() > pts.last().unwrap()[1].as_f64().unwrap(),
            "vertical stem should trace top->bottom: {pts:?}"
        );
    }
}

#[test]
fn t_junctions_preserve_unbroken_through_bars() {
    // Inverted T (`⊥`) on 120x120 px (12x12 mm): row-major scan hits the top endpoint
    // (50, 20) first and walks south into the horizontal through-bar at (50, 70).
    let mut ink = RgbaImage::new(120, 120);
    for x in 20..=80 {
        ink.put_pixel(x, 70, PEN);
    }
    for y in 20..=70 {
        ink.put_pixel(50, y, PEN);
    }
    let (_, paths) = with_pen(
        &ink,
        0.35,
        handwriting_core::writerstudio::Compensation::Off,
    );
    let paths = paths.as_array().unwrap();
    assert_eq!(
        paths.len(),
        2,
        "expected exactly 2 strokes (stem + unbroken base bar), got {paths:?}"
    );
    let has_full_base = paths.iter().any(|s| {
        let pts = s["pts"].as_array().unwrap();
        let x0 = pts.first().unwrap()[0].as_f64().unwrap();
        let x1 = pts.last().unwrap()[0].as_f64().unwrap();
        let y0 = pts.first().unwrap()[1].as_f64().unwrap();
        let y1 = pts.last().unwrap()[1].as_f64().unwrap();
        (x1 - x0).abs() > 5.5 && (y1 - y0).abs() < 0.2
    });
    assert!(
        has_full_base,
        "horizontal base bar was hijacked at T-junction: {paths:?}"
    );
}

#[test]
fn small_punctuation_rings_keep_round_loop_geometry() {
    // Small ring (`。` / `°` scale, radius ~2.6 px) on 120x120 px (12x12 mm).
    let ink = RgbaImage::from_fn(120, 120, |x, y| {
        let r = (x as f32 - 60.).hypot(y as f32 - 60.);
        if (2.1..=3.1).contains(&r) {
            PEN
        } else {
            Rgba([0; 4])
        }
    });
    let (_, paths) = with_pen(
        &ink,
        0.35,
        handwriting_core::writerstudio::Compensation::Off,
    );
    let paths = paths.as_array().unwrap();
    assert_eq!(paths.len(), 1, "expected 1 closed ring, got {paths:?}");
    let pts = paths[0]["pts"].as_array().unwrap();
    assert_eq!(pts.first(), pts.last(), "ring must stay closed: {pts:?}");
    assert!(
        pts.len() >= 8,
        "small ring collapsed under excessive DP tolerance ({} pts): {pts:?}",
        pts.len()
    );
}

#[test]
fn paired_width_compensation_keeps_extra_passes_next_to_parent_in_radical_order() {
    use handwriting_core::writerstudio::{Compensation::Full, Pen};
    // Thick horizontal bars across a 2-character canopy + left/right + base line
    // (width 28 mm, height 12 mm at 10 px/mm) where Compensation::Full with pen=0.35 mm
    // emits offset passes > 0.21 mm away from their parent stroke.
    let mut ink = RgbaImage::new(280, 120);
    let draw_bar = |img: &mut RgbaImage, x0: u32, x1: u32, yc: u32, half_t: u32| {
        for y in yc.saturating_sub(half_t)..=(yc + half_t).min(img.height() - 1) {
            for x in x0..=x1.min(img.width() - 1) {
                img.put_pixel(x, y, PEN);
            }
        }
    };
    for ox in [18u32, 160u32] {
        // Canopy
        draw_bar(&mut ink, ox, ox + 96, 18, 4);
        // Left radical bars
        draw_bar(&mut ink, ox + 4, ox + 40, 42, 4);
        draw_bar(&mut ink, ox + 4, ox + 40, 62, 4);
        draw_bar(&mut ink, ox + 4, ox + 40, 82, 4);
        // Right radical bars
        draw_bar(&mut ink, ox + 56, ox + 92, 42, 4);
        draw_bar(&mut ink, ox + 56, ox + 92, 62, 4);
        draw_bar(&mut ink, ox + 56, ox + 92, 82, 4);
        // Base
        draw_bar(&mut ink, ox, ox + 96, 102, 4);
    }
    let project = handwriting_core::writerstudio::trace_with_pen(
        &ink,
        28.,
        Pen {
            diameter_mm: 0.35,
            compensation: Full,
        },
        &Cancellation::default(),
    )
    .unwrap();
    assert!(
        project.extra_strokes() > 0,
        "expected extra compensation strokes"
    );
    let mut bytes = Vec::new();
    project.write_plotter_json(0.35, &mut bytes).unwrap();
    let doc: Value = serde_json::from_slice(&bytes).unwrap();
    let strokes = doc["pages"][0]["blocks"][0]["strokes"].as_array().unwrap();
    let mut prev_center_y = 0.0_f64;
    let mut prev_x0 = 0.0_f64;
    let mut primary_tags = Vec::new();
    for (i, s) in strokes.iter().enumerate() {
        let kind = s["kind"].as_str().unwrap();
        let pts = s["pts"].as_array().unwrap();
        let x0 = pts.first().unwrap()[0].as_f64().unwrap();
        let x1 = pts.last().unwrap()[0].as_f64().unwrap();
        let y = pts.first().unwrap()[1].as_f64().unwrap();
        assert!(x1 > x0, "stroke {i} ({kind}) reversed: {x0} -> {x1}");
        if kind == "centerline" {
            prev_center_y = y;
            prev_x0 = x0;
            let local_x = if x0 < 14.0 { x0 - 1.8 } else { x0 - 16.0 };
            let tag = if y < 2.8 {
                "T"
            } else if y > 9.2 {
                "B"
            } else if local_x < 4.8 {
                "L"
            } else {
                "R"
            };
            primary_tags.push(tag);
        } else if kind == "extra" {
            assert!(
                (y - prev_center_y).abs() < 0.8 && (x0 - prev_x0).abs() < 1.2,
                "extra stroke {i} separated from parent bar: parent=({prev_x0:.2},{prev_center_y:.2}) extra=({x0:.2},{y:.2})"
            );
        }
    }
    assert_eq!(
        primary_tags,
        [
            "T", "L", "L", "L", "R", "R", "R", "B", "T", "L", "L", "L", "R", "R", "R", "B"
        ]
    );
}

#[test]
fn junction_anchored_na_folds_and_hooked_stems_follow_human_order() {
    use handwriting_core::writerstudio::Compensation::Off;
    let draw_line = |img: &mut RgbaImage, p0: (f64, f64), p1: (f64, f64)| {
        let steps = (p1.0 - p0.0).hypot(p1.1 - p0.1).ceil().max(1.0) as i32;
        for i in 0..=steps {
            let t = i as f64 / steps as f64;
            let x = (p0.0 + (p1.0 - p0.0) * t).round() as u32;
            let y = (p0.1 + (p1.1 - p0.1) * t).round() as u32;
            if x < img.width() && y < img.height() {
                img.put_pixel(x, y, PEN);
            }
        }
    };
    let find_stroke = |paths: &Value, pred: &dyn Fn([f64; 2], [f64; 2]) -> bool| {
        paths
            .as_array()
            .unwrap()
            .iter()
            .find_map(|s| {
                let pts = s["pts"].as_array().unwrap();
                let a = [
                    pts.first().unwrap()[0].as_f64().unwrap(),
                    pts.first().unwrap()[1].as_f64().unwrap(),
                ];
                let b = [
                    pts.last().unwrap()[0].as_f64().unwrap(),
                    pts.last().unwrap()[1].as_f64().unwrap(),
                ];
                pred(a, b).then_some((a, b))
            })
            .unwrap_or_else(|| panic!("expected stroke not found in {paths}"))
    };

    // 1. `木`-like cross + `捺` (\) attached to center junction.
    let mut na = RgbaImage::new(120, 120);
    draw_line(&mut na, (20., 40.), (100., 40.));
    draw_line(&mut na, (60., 16.), (60., 104.));
    draw_line(&mut na, (60., 40.), (96., 92.));
    let (_, na_paths) = with_pen(&na, 0.35, Off);
    let (a, b) = find_stroke(&na_paths, &|a, b| {
        (b[0] - a[0]).abs() > 2.0 && (b[1] - a[1]).abs() > 3.0
    });
    assert!(
        b[0] > a[0] && b[1] < a[1],
        "捺 traced backwards: {a:?} -> {b:?}"
    );

    // 2. `区`-like overhanging top bar + `竖折` (└).
    let mut shuzhe = RgbaImage::new(120, 120);
    draw_line(&mut shuzhe, (16., 24.), (104., 24.));
    draw_line(&mut shuzhe, (28., 24.), (28., 88.));
    draw_line(&mut shuzhe, (28., 88.), (96., 88.));
    let (_, sz_paths) = with_pen(&shuzhe, 0.35, Off);
    let (a, b) = find_stroke(&sz_paths, &|a, b| {
        (b[0] - a[0]).abs() > 4.0 && (b[1] - a[1]).abs() > 4.0
    });
    assert!(
        b[0] > a[0] && b[1] < a[1],
        "竖折 traced backwards: {a:?} -> {b:?}"
    );

    // 3. `日`-like overhanging left stem + `横折` (┐).
    let mut hengzhe = RgbaImage::new(120, 120);
    draw_line(&mut hengzhe, (26., 18.), (26., 102.));
    draw_line(&mut hengzhe, (26., 32.), (88., 32.));
    draw_line(&mut hengzhe, (88., 32.), (88., 92.));
    let (_, hz_paths) = with_pen(&hengzhe, 0.35, Off);
    let (a, b) = find_stroke(&hz_paths, &|a, b| {
        (b[0] - a[0]).abs() > 4.0 && (b[1] - a[1]).abs() > 4.0
    });
    assert!(
        b[0] > a[0] && b[1] < a[1],
        "横折 traced backwards: {a:?} -> {b:?}"
    );

    // 4. `丁`-like top bar + `竖钩` (亅) with pronounced hook valley.
    let mut gou = RgbaImage::new(120, 120);
    draw_line(&mut gou, (18., 26.), (102., 26.));
    draw_line(&mut gou, (64., 26.), (64., 96.));
    draw_line(&mut gou, (64., 96.), (46., 82.));
    let (_, gou_paths) = with_pen(&gou, 0.35, Off);
    let (a, b) = find_stroke(&gou_paths, &|a, b| (b[1] - a[1]).abs() > 4.0);
    assert!(
        a[1] > b[1],
        "竖钩 traced upward from hook tip: {a:?} -> {b:?}"
    );

    // 5. `扌`-like 3 px vertical stem + thicker rising `提画` (㇀) creating an acute
    // junction neck jog: the stem must continue straight through and the rising flick
    // must keep left-to-right upward human direction.
    let mut ti = RgbaImage::new(120, 120);
    for dx in -1i32..=1 {
        draw_line(&mut ti, (62. + dx as f64, 16.), (62. + dx as f64, 104.));
    }
    for i in 0..=60 {
        let t = i as f64 / 60.0;
        let cx = 20.0 + 44.0 * t;
        let cy = 72.0 - 20.0 * t;
        let r = 1.2 + 2.2 * t;
        let ri = r.ceil() as i32;
        for dy in -ri..=ri {
            for dx in -ri..=ri {
                if (dx as f64).hypot(dy as f64) <= r {
                    ti.put_pixel(
                        (cx.round() as i32 + dx) as u32,
                        (cy.round() as i32 + dy) as u32,
                        PEN,
                    );
                }
            }
        }
    }
    let (_, ti_paths) = with_pen(&ti, 0.35, Off);
    let (a, b) = find_stroke(&ti_paths, &|a, b| (b[0] - a[0]).abs() > 2.5);
    assert!(
        b[0] > a[0] && b[1] > a[1],
        "提画 reversed: {a:?} -> {b:?}; all={ti_paths}"
    );
}

#[test]
fn semi_enclosed_radicals_follow_human_order_on_real_cjk_glyphs() {
    use handwriting_core::writerstudio::Compensation::Off;
    let cjk_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/font_assets/霞鹜文楷.ttf");
    let cjk_bytes = std::fs::read(&cjk_path).expect("bundled CJK font");
    let font = fontdue::Font::from_bytes(cjk_bytes, fontdue::FontSettings::default()).unwrap();

    let render_char = |ch: char| -> RgbaImage {
        let (metrics, bitmap) = font.rasterize(ch, 96.0);
        let mut img = RgbaImage::new(140, 140);
        let ox = ((140 - metrics.width as i32) / 2).max(0);
        let oy = ((140 - metrics.height as i32) / 2).max(0);
        for y in 0..metrics.height {
            for x in 0..metrics.width {
                let a = bitmap[y * metrics.width + x];
                if a >= 96 {
                    let px = (ox + x as i32) as u32;
                    let py = (oy + y as i32) as u32;
                    if px < 140 && py < 140 {
                        img.put_pixel(px, py, Rgba([28, 40, 68, a]));
                    }
                }
            }
        }
        img
    };

    let bbox = |s: &Value| -> (f64, f64, f64, f64) {
        let pts = s["pts"].as_array().unwrap();
        let (mut l, mut r, mut t, mut b) = (
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
        );
        for p in pts {
            let x = p[0].as_f64().unwrap();
            let y_down = 14.0 - p[1].as_f64().unwrap();
            l = l.min(x);
            r = r.max(x);
            t = t.min(y_down);
            b = b.max(y_down);
        }
        (l, t, r, b)
    };

    // 远: enclosed `元` core must finish before the bottom sweeping `平捺` of `辶`.
    let (_, yuan_far) = with_pen(&render_char('远'), 0.35, Off);
    let far_arr = yuan_far.as_array().unwrap();
    let (all_l, all_t, all_r, all_b) = far_arr.iter().map(bbox).fold(
        (
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        ),
        |a, b| (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3)),
    );
    let far_w = all_r - all_l;
    let far_h = all_b - all_t;
    let sweep_idx = far_arr
        .iter()
        .enumerate()
        .filter(|(_, s)| {
            let (l, t, r, b) = bbox(s);
            (r - l) >= 0.58 * far_w
                && b >= all_t + 0.78 * far_h
                && l <= all_l + 0.34 * far_w
                && t >= all_t + 0.58 * far_h
        })
        .max_by(|a, b| {
            let ba = bbox(a.1);
            let bb = bbox(b.1);
            (ba.2 - ba.0).total_cmp(&(bb.2 - bb.0))
        })
        .map(|(i, _)| i)
        .unwrap_or_else(|| panic!("expected bottom sweep stroke in 远, got {yuan_far}"));
    let outer_min_idx = far_arr
        .iter()
        .enumerate()
        .filter(|(_, s)| {
            let (l, t, r, b) = bbox(s);
            let is_sweep = (r - l) >= 0.58 * far_w
                && b >= all_t + 0.78 * far_h
                && l <= all_l + 0.34 * far_w
                && t >= all_t + 0.58 * far_h;
            let is_wing =
                r <= all_l + 0.38 * far_w && b <= all_t + 0.92 * far_h && (b - t) <= 0.65 * far_h;
            is_sweep || is_wing
        })
        .map(|(i, _)| i)
        .min()
        .unwrap_or_else(|| panic!("expected outer 辶 strokes in 远, got {yuan_far}"));
    let core_max_idx = far_arr
        .iter()
        .enumerate()
        .filter(|(_, s)| {
            let (l, _t, _r, b) = bbox(s);
            l >= all_l + 0.25 * far_w && b <= all_t + 0.85 * far_h
        })
        .map(|(i, _)| i)
        .max()
        .unwrap_or_else(|| panic!("expected inner 元 strokes in 远, got {yuan_far}"));
    assert!(
        outer_min_idx > core_max_idx && sweep_idx > core_max_idx,
        "远: all outer 辶 strokes (min {outer_min_idx}, sweep {sweep_idx}) must come after inner 元 core (max {core_max_idx}); all={yuan_far}"
    );

    // 原: outer `厂` frame strokes must precede the enclosed `白`/`小` core.
    let (_, yuan_orig) = with_pen(&render_char('原'), 0.35, Off);
    let orig_arr = yuan_orig.as_array().unwrap();
    let (ol, ot, or, ob) = orig_arr.iter().map(bbox).fold(
        (
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        ),
        |a, b| (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3)),
    );
    let orig_w = or - ol;
    let orig_h = ob - ot;
    let outer_max_idx = orig_arr
        .iter()
        .enumerate()
        .filter(|(_, s)| {
            let (l, _t, r, b) = bbox(s);
            ((r - l) >= 0.55 * orig_w && b <= ot + 0.36 * orig_h)
                || (l <= ol + 0.24 * orig_w && r <= ol + 0.38 * orig_w && (b - _t) >= 0.48 * orig_h)
        })
        .map(|(i, _)| i)
        .max()
        .unwrap_or_else(|| panic!("expected outer 厂 strokes in 原, got {yuan_orig}"));
    let inner_min_idx = orig_arr
        .iter()
        .enumerate()
        .filter(|(_, s)| {
            let (l, t, _r, _b) = bbox(s);
            l >= ol + 0.28 * orig_w && t >= ot + 0.22 * orig_h
        })
        .map(|(i, _)| i)
        .min()
        .unwrap_or_else(|| panic!("expected inner core strokes in 原, got {yuan_orig}"));
    assert!(
        outer_max_idx < inner_min_idx,
        "原: outer 厂 max idx {outer_max_idx} must precede inner core min idx {inner_min_idx}; all={yuan_orig}"
    );
}

#[test]
fn loop_walls_and_crossing_strokes_stay_unbroken_on_real_cjk_glyphs() {
    use handwriting_core::writerstudio::Compensation::Off;
    let cjk_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/font_assets/霞鹜文楷.ttf");
    let cjk_bytes = std::fs::read(&cjk_path).expect("bundled CJK font");
    let font = fontdue::Font::from_bytes(cjk_bytes, fontdue::FontSettings::default()).unwrap();

    let render_char = |ch: char, px: f32, side: u32| -> RgbaImage {
        let (metrics, bitmap) = font.rasterize(ch, px);
        let mut img = RgbaImage::new(side, side);
        let ox = ((side as i32 - metrics.width as i32) / 2).max(0);
        let oy = ((side as i32 - metrics.height as i32) / 2).max(0);
        for y in 0..metrics.height {
            for x in 0..metrics.width {
                let a = bitmap[y * metrics.width + x];
                if a >= 96 {
                    let ix = (ox + x as i32) as u32;
                    let iy = (oy + y as i32) as u32;
                    if ix < side && iy < side {
                        img.put_pixel(ix, iy, Rgba([28, 40, 68, a]));
                    }
                }
            }
        }
        img
    };

    let render_with_scale = |img: &RgbaImage, width_mm: f64| -> Vec<Value> {
        let pen = handwriting_core::writerstudio::Pen {
            diameter_mm: 0.35,
            compensation: Off,
        };
        let mut out = Vec::new();
        handwriting_core::writerstudio::trace_with_pen(
            img,
            width_mm,
            pen,
            &Cancellation::default(),
        )
        .unwrap()
        .write(&mut out)
        .unwrap();
        let doc: Value = serde_json::from_slice(&out).unwrap();
        doc["doc"]["objects"][0]["strokes"]
            .as_array()
            .unwrap()
            .clone()
    };

    let pts_of = |s: &Value| -> Vec<[f64; 2]> {
        s["pts"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()])
            .collect()
    };
    let stroke_len = |pts: &[[f64; 2]]| -> f64 {
        pts.windows(2)
            .map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]))
            .sum()
    };

    // Real CJK glyphs at both 34 px (~0.148 mm/px) and 64 px (~0.148 mm/px):
    // zero 2-point upward micro-stubs (bottom-left +Y up => pts[1][1] > pts[0][1]).
    for (px, side) in [(34.0_f32, 72_u32), (64.0_f32, 96_u32)] {
        let width_mm = side as f64 * 0.148;
        for ch in ['回', '画', '木', '王', '丰', '十', '井'] {
            let img = render_char(ch, px, side);
            let st = render_with_scale(&img, width_mm);
            let up_stubs = st
                .iter()
                .filter(|s| {
                    let pts = pts_of(s);
                    pts.len() == 2 && stroke_len(&pts) <= 0.30 && pts[1][1] > pts[0][1]
                })
                .count();
            assert_eq!(
                up_stubs, 0,
                "{ch} ({px}px) still has upward 1px stubs: {st:?}"
            );
        }
    }

    // `十` at 64 px: 2 unbroken strokes, horizontal left->right before vertical top->bottom.
    let shi = render_with_scale(&render_char('十', 64.0, 96), 96.0 * 0.148);
    assert_eq!(shi.len(), 2, "十 expected 2 unbroken strokes, got {shi:?}");
    let h_pts = pts_of(&shi[0]);
    let v_pts = pts_of(&shi[1]);
    assert!(
        h_pts.last().unwrap()[0] > h_pts[0][0],
        "十 horizontal reversed"
    );
    assert!(
        v_pts[0][1] > v_pts.last().unwrap()[1],
        "十 vertical reversed"
    );

    // `井` at 64 px: unbroken horizontal and vertical bars (<= 5 strokes).
    let jing = render_with_scale(&render_char('井', 64.0, 96), 96.0 * 0.148);
    assert!(
        jing.len() <= 5,
        "井 expected <= 5 strokes, got {}: {jing:?}",
        jing.len()
    );

    // `丰` at 64 px: vertical stem spans across all 3 horizontals, each bar left->right.
    let feng = render_with_scale(&render_char('丰', 64.0, 96), 96.0 * 0.148);
    let bars: Vec<_> = feng
        .iter()
        .map(pts_of)
        .filter(|pts| {
            let dx = (pts.last().unwrap()[0] - pts[0][0]).abs();
            let dy = (pts.last().unwrap()[1] - pts[0][1]).abs();
            dx >= 2.0 && dx > dy * 1.8
        })
        .collect();
    assert!(
        bars.len() >= 3,
        "丰 expected 3 full horizontal bars, got {feng:?}"
    );
    for b in &bars {
        assert!(b.last().unwrap()[0] > b[0][0], "丰 bar reversed: {b:?}");
    }
    let stem_spans = feng.iter().map(pts_of).any(|pts| {
        let h = (pts[0][1] - pts.last().unwrap()[1]).abs();
        let w = (pts[0][0] - pts.last().unwrap()[0]).abs();
        h >= 4.0 && h > w * 2.0
    });
    assert!(stem_spans, "丰 missing unbroken vertical stem: {feng:?}");

    // Negative guards: `=` stays 2 strokes, dashed `- - -` stays 3 strokes, `口` stays 3 strokes, `0` stays 1 loop.
    let mut eq_img = RgbaImage::new(80, 80);
    for x in 18..=62 {
        eq_img.put_pixel(x, 30, PEN);
        eq_img.put_pixel(x, 48, PEN);
    }
    assert_eq!(
        render_with_scale(&eq_img, 12.0).len(),
        2,
        "`=` must stay 2 bars"
    );

    let mut dash_img = RgbaImage::new(100, 72);
    for (x0, x1) in [(8, 28), (38, 58), (68, 88)] {
        for x in x0..=x1 {
            dash_img.put_pixel(x, 36, PEN);
        }
    }
    assert_eq!(
        render_with_scale(&dash_img, 14.8).len(),
        3,
        "dashed line without crossing witness must stay 3 segments"
    );

    let mut box_img = RgbaImage::new(80, 80);
    for x in 20..=60 {
        box_img.put_pixel(x, 20, PEN);
        box_img.put_pixel(x, 60, PEN);
    }
    for y in 20..=60 {
        box_img.put_pixel(20, y, PEN);
        box_img.put_pixel(60, y, PEN);
    }
    assert_eq!(
        render_with_scale(&box_img, 12.0).len(),
        3,
        "`口` box must stay 3 decomposed strokes"
    );

    let ring_img = RgbaImage::from_fn(80, 80, |x, y| {
        let r = (x as f32 - 40.0).hypot(y as f32 - 40.0);
        if (18.0..=21.0).contains(&r) {
            PEN
        } else {
            Rgba([0; 4])
        }
    });
    assert_eq!(
        render_with_scale(&ring_img, 12.0).len(),
        1,
        "round ring `0` must stay 1 closed loop"
    );

    // Real Kai-script `口` (64px, footed corners) decomposes into 3 main walls (+ up to 2 tiny serif feet).
    let kou = render_with_scale(&render_char('口', 64.0, 96), 96.0 * 0.148);
    let kou_main = kou.iter().filter(|s| stroke_len(&pts_of(s)) >= 2.0).count();
    assert!(
        (3..=5).contains(&kou.len()) && kou_main == 3,
        "real Kai `口` expected 3 main walls (+optional tiny serif feet), got main={kou_main}, all={kou:?}"
    );

    // Real Kai-script `千` and `禾`: top flat `撇` must not be flipped bottom-left -> top-right.
    for ch in ['千', '禾'] {
        let st = render_with_scale(&render_char(ch, 64.0, 96), 96.0 * 0.148);
        let top_pie = st
            .iter()
            .map(pts_of)
            .max_by(|a, b| {
                a[0][1]
                    .max(a.last().unwrap()[1])
                    .total_cmp(&b[0][1].max(b.last().unwrap()[1]))
            })
            .unwrap();
        let (p0, p1) = (top_pie[0], *top_pie.last().unwrap());
        let reversed_pie = p1[0] > p0[0] && p1[1] > p0[1] && (p1[1] - p0[1]) > 0.20;
        assert!(
            !reversed_pie,
            "{ch} top flat `撇` was reversed bottom-left -> top-right: {p0:?} -> {p1:?}"
        );
    }
}

#[test]
fn crossing_junctions_prevent_hijack_and_preserve_ltr_bars_on_jian_and_fang() {
    use handwriting_core::writerstudio::{Compensation::Off, Pen, trace_with_pen};
    let cjk_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/font_assets/霞鹜文楷.ttf");
    let cjk_bytes = std::fs::read(&cjk_path).expect("bundled CJK font");
    let font = fontdue::Font::from_bytes(cjk_bytes, fontdue::FontSettings::default()).unwrap();

    let trace_glyph = |ch: char, px: f32, side: u32| -> (f64, Vec<Vec<[f64; 2]>>) {
        let (metrics, bitmap) = font.rasterize(ch, px);
        let mut img = RgbaImage::new(side, side);
        let ox = ((side as i32 - metrics.width as i32) / 2).max(0);
        let oy = ((side as i32 - metrics.height as i32) / 2).max(0);
        for y in 0..metrics.height {
            for x in 0..metrics.width {
                let a = bitmap[y * metrics.width + x];
                if a >= 96 {
                    let ix = (ox + x as i32) as u32;
                    let iy = (oy + y as i32) as u32;
                    if ix < side && iy < side {
                        img.put_pixel(ix, iy, Rgba([28, 40, 68, a]));
                    }
                }
            }
        }
        let width_mm = side as f64 * 0.148;
        let pen = Pen {
            diameter_mm: 0.35,
            compensation: Off,
        };
        let mut out = Vec::new();
        trace_with_pen(&img, width_mm, pen, &Cancellation::default())
            .unwrap()
            .write(&mut out)
            .unwrap();
        let doc: Value = serde_json::from_slice(&out).unwrap();
        let strokes = doc["doc"]["objects"][0]["strokes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| {
                s["pts"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|p| [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()])
                    .collect::<Vec<_>>()
            })
            .collect();
        (width_mm, strokes)
    };

    // `建` at 64px and 96px: the `聿` vertical stem must descend cleanly without getting
    // hijacked ~90° eastward into the bottom horizontal bar.
    for (px, side, min_stem_h) in [(64.0_f32, 96_u32, 3.0_f64), (96.0_f32, 140_u32, 4.5_f64)] {
        let (w_mm, strokes) = trace_glyph('建', px, side);
        let right_half = 0.45 * w_mm;
        let has_stem = strokes.iter().any(|pts| {
            let (p0, p1) = (pts[0], *pts.last().unwrap());
            let dx = (p1[0] - p0[0]).abs();
            let dy = p0[1] - p1[1]; // +Y up => top-to-bottom has dy > 0
            p0[0] > right_half && dy >= min_stem_h && dx <= 0.45 * dy
        });
        assert!(
            has_stem,
            "建 ({px}px) missing clean vertical `聿` stem: {strokes:?}"
        );
        // Only checks eastward hijack into the bottom horizontal bar of `聿` (right side of `建`).
        let hijacked = strokes.iter().any(|pts| {
            let (p0, p1) = (pts[0], *pts.last().unwrap());
            let min_y = pts.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min);
            let max_y = pts.iter().map(|p| p[1]).fold(f64::NEG_INFINITY, f64::max);
            p0[0] > right_half && (p1[0] - p0[0]) >= 2.0 && (max_y - min_y) >= 3.0
        });
        assert!(
            !hijacked,
            "建 ({px}px) vertical `聿` stem hijacked into horizontal bar: {strokes:?}"
        );
    }

    // `方` at 64px and 96px: top horizontal bar must stay intact left-to-right and must not
    // fuse from the right tip backwards into `撇`/`横折钩`.
    for (px, side, min_bar_w) in [(64.0_f32, 96_u32, 5.0_f64), (96.0_f32, 140_u32, 8.0_f64)] {
        let (_, strokes) = trace_glyph('方', px, side);
        let max_y = strokes
            .iter()
            .flatten()
            .map(|p| p[1])
            .fold(f64::NEG_INFINITY, f64::max);
        let has_ltr_bar = strokes.iter().any(|pts| {
            let (p0, p1) = (pts[0], *pts.last().unwrap());
            let dx = p1[0] - p0[0];
            let dy = (p1[1] - p0[1]).abs();
            p0[1] >= max_y - 0.35 * min_bar_w - 2.0 && dx >= min_bar_w && dy <= 0.25 * dx
        });
        assert!(
            has_ltr_bar,
            "方 ({px}px) top horizontal bar fragmented or missing LTR bar: {strokes:?}"
        );
    }

    // Small-size (24px) parallel-bar negative guard: widening lateral_lim for dot_tt >= 0.94
    // must not fuse separate horizontal bars on `三`/`王`/`目`/`日`/`丰`.
    // At 24px, `目`/`日` trace their outer frame as a closed loop so only inner bars are separate.
    for (ch, min_bars) in [('三', 3), ('王', 3), ('目', 2), ('日', 1), ('丰', 3)] {
        let (_, strokes) = trace_glyph(ch, 24.0, 72);
        let bars = strokes
            .iter()
            .filter(|pts| {
                let dx = (pts.last().unwrap()[0] - pts[0][0]).abs();
                let dy = (pts.last().unwrap()[1] - pts[0][1]).abs();
                dx >= 0.9 && dx >= dy * 1.6
            })
            .count();
        assert!(
            bars >= min_bars,
            "{ch} (24px) expected >= {min_bars} distinct horizontal bars, got {bars}: {strokes:?}"
        );
    }
}

#[test]
fn full_three_sided_and_symmetric_glyphs_follow_human_order_on_real_cjk() {
    use handwriting_core::writerstudio::{Compensation::Off, Pen, trace_with_pen};
    let cjk_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/font_assets/霞鹜文楷.ttf");
    let cjk_bytes = std::fs::read(&cjk_path).expect("bundled CJK font");
    let font = fontdue::Font::from_bytes(cjk_bytes, fontdue::FontSettings::default()).unwrap();

    let render_strokes = |ch: char, px: f32, side: u32| -> (f64, Vec<Vec<[f64; 2]>>) {
        let (metrics, bitmap) = font.rasterize(ch, px);
        let mut img = RgbaImage::new(side, side);
        let ox = ((side as i32 - metrics.width as i32) / 2).max(0);
        let oy = ((side as i32 - metrics.height as i32) / 2).max(0);
        for y in 0..metrics.height {
            for x in 0..metrics.width {
                let a = bitmap[y * metrics.width + x];
                if a >= 96 {
                    let ix = (ox + x as i32) as u32;
                    let iy = (oy + y as i32) as u32;
                    if ix < side && iy < side {
                        img.put_pixel(ix, iy, Rgba([28, 40, 68, a]));
                    }
                }
            }
        }
        let width_mm = side as f64 * 0.148;
        let pen = Pen {
            diameter_mm: 0.35,
            compensation: Off,
        };
        let mut out = Vec::new();
        trace_with_pen(&img, width_mm, pen, &Cancellation::default())
            .unwrap()
            .write(&mut out)
            .unwrap();
        let doc: Value = serde_json::from_slice(&out).unwrap();
        let strokes = doc["doc"]["objects"][0]["strokes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| {
                s["pts"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|p| [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()])
                    .collect()
            })
            .collect();
        (width_mm, strokes)
    };
    let bbox_down = |pts: &[[f64; 2]], h: f64| -> (f64, f64, f64, f64) {
        pts.iter().fold(
            (
                f64::INFINITY,
                f64::INFINITY,
                f64::NEG_INFINITY,
                f64::NEG_INFINITY,
            ),
            |a, &[x, y]| {
                let yd = h - y;
                (a.0.min(x), a.1.min(yd), a.2.max(x), a.3.max(yd))
            },
        )
    };
    let glyph_bounds = |st: &[Vec<[f64; 2]>], h: f64| -> (f64, f64, f64, f64) {
        st.iter().fold(
            (
                f64::INFINITY,
                f64::INFINITY,
                f64::NEG_INFINITY,
                f64::NEG_INFINITY,
            ),
            |a, pts| {
                let b = bbox_down(pts, h);
                (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3))
            },
        )
    };

    for (px, side) in [(64.0_f32, 96_u32), (96.0_f32, 140_u32)] {
        // 1. Full enclosure `囗`: `回` and `国`.
        for ch in ['回', '国'] {
            let (h, st) = render_strokes(ch, px, side);
            let (cl, ct, cr, cb) = glyph_bounds(&st, h);
            let (cw, ch_h) = (cr - cl, cb - ct);
            let seal_idx = st
                .iter()
                .enumerate()
                .filter(|(_, s)| {
                    let (l, t, r, b) = bbox_down(s, h);
                    (r - l) >= 0.55 * cw && t >= ct + 0.72 * ch_h && (b - t) <= 0.25 * ch_h
                })
                .map(|(i, _)| i)
                .next_back()
                .unwrap_or_else(|| panic!("{ch} ({px}px) missing bottom seal bar: {st:?}"));
            let inner_indices: Vec<usize> = st
                .iter()
                .enumerate()
                .filter(|(_, s)| {
                    let (l, t, r, b) = bbox_down(s, h);
                    l >= cl + 0.06 * cw
                        && r <= cr - 0.06 * cw
                        && t >= ct + 0.06 * ch_h
                        && b <= cb - 0.05 * ch_h
                        && (r - l) <= 0.82 * cw
                        && (b - t) <= 0.84 * ch_h
                })
                .map(|(i, _)| i)
                .collect();
            assert!(
                !inner_indices.is_empty(),
                "{ch} ({px}px) missing inner core"
            );
            let outer_open_min = st
                .iter()
                .enumerate()
                .filter(|(_, s)| {
                    let (l, t, r, b) = bbox_down(s, h);
                    let is_left =
                        l <= cl + 0.18 * cw && r <= cl + 0.30 * cw && (b - t) >= 0.35 * ch_h;
                    let is_tr =
                        r >= cr - 0.18 * cw && t <= ct + 0.22 * ch_h && (b - t) >= 0.45 * ch_h;
                    is_left || is_tr
                })
                .map(|(i, _)| i)
                .min()
                .unwrap_or_else(|| panic!("{ch} ({px}px) missing outer frame: {st:?}"));
            let inner_min = *inner_indices.iter().min().unwrap();
            let inner_max = *inner_indices.iter().max().unwrap();
            assert!(
                outer_open_min < inner_min && inner_max < seal_idx,
                "{ch} ({px}px): expected outer_open ({outer_open_min}) < inner ({inner_min}..={inner_max}) < seal ({seal_idx}); strokes={st:?}"
            );
        }

        // 2. Left three-sided enclosure `匚`: `区`, `医`, `匠`.
        for ch in ['区', '医', '匠'] {
            let (h, st) = render_strokes(ch, px, side);
            let (cl, ct, cr, cb) = glyph_bounds(&st, h);
            let (cw, ch_h) = (cr - cl, cb - ct);
            let top_idx = st
                .iter()
                .enumerate()
                .filter(|(_, s)| {
                    let (l, _t, r, b) = bbox_down(s, h);
                    (r - l) >= 0.55 * cw && b <= ct + 0.28 * ch_h
                })
                .map(|(i, _)| i)
                .next()
                .unwrap_or_else(|| panic!("{ch} ({px}px) missing top bar: {st:?}"));
            assert!(
                st[top_idx].last().unwrap()[0] > st[top_idx][0][0],
                "{ch} ({px}px) top bar reversed: {:?}",
                st[top_idx]
            );
            let bot_idx = st
                .iter()
                .enumerate()
                .filter(|(_, s)| {
                    let (l, t, r, b) = bbox_down(s, h);
                    let is_bot_bar =
                        (r - l) >= 0.55 * cw && t >= ct + 0.72 * ch_h && (b - t) <= 0.28 * ch_h;
                    let is_bot_fold = l <= cl + 0.24 * cw
                        && b >= ct + 0.74 * ch_h
                        && (r - l) >= 0.55 * cw
                        && (b - t) >= 0.50 * ch_h;
                    is_bot_bar || is_bot_fold
                })
                .map(|(i, _)| i)
                .next_back()
                .unwrap_or_else(|| panic!("{ch} ({px}px) missing bottom bar/fold: {st:?}"));
            let inner_indices: Vec<usize> = st
                .iter()
                .enumerate()
                .filter(|(i, s)| {
                    if *i == top_idx || *i == bot_idx {
                        return false;
                    }
                    let (l, t, r, b) = bbox_down(s, h);
                    let is_left_stem =
                        l <= cl + 0.24 * cw && r <= cl + 0.38 * cw && (b - t) >= 0.48 * ch_h;
                    let is_tiny = (r - l) <= 0.16 * cw && (b - t) <= 0.16 * ch_h;
                    !is_left_stem && !is_tiny && b <= cb - 0.05 * ch_h && t >= ct + 0.03 * ch_h
                })
                .map(|(i, _)| i)
                .collect();
            assert!(
                !inner_indices.is_empty(),
                "{ch} ({px}px) missing inner strokes"
            );
            let inner_min = *inner_indices.iter().min().unwrap();
            let inner_max = *inner_indices.iter().max().unwrap();
            assert!(
                top_idx < inner_min && inner_max < bot_idx,
                "{ch} ({px}px): expected top ({top_idx}) < inner ({inner_min}..={inner_max}) < bottom ({bot_idx}); strokes={st:?}"
            );
        }

        // 3. Lower three-sided enclosure `凵`: `凶`, `画`.
        for ch in ['凶', '画'] {
            let (h, st) = render_strokes(ch, px, side);
            let (cl, ct, cr, cb) = glyph_bounds(&st, h);
            let (cw, ch_h) = (cr - cl, cb - ct);
            let cradle_min = st
                .iter()
                .enumerate()
                .filter(|(_, s)| {
                    let (l, t, r, b) = bbox_down(s, h);
                    let is_u_full = l <= cl + 0.22 * cw
                        && r >= cr - 0.22 * cw
                        && b >= ct + 0.78 * ch_h
                        && (b - t) >= 0.35 * ch_h
                        && s.iter()
                            .filter(|p| h - p[1] < ct + 0.45 * ch_h)
                            .all(|p| p[0] <= cl + 0.34 * cw || p[0] >= cr - 0.34 * cw);
                    let is_u_fold = l <= cl + 0.22 * cw
                        && b >= ct + 0.78 * ch_h
                        && (r - l) >= 0.58 * cw
                        && (b - t) >= 0.35 * ch_h;
                    let is_u_right = l >= cr - 0.28 * cw
                        && b >= ct + 0.75 * ch_h
                        && (b - t) >= 0.35 * ch_h
                        && (r - l) <= 0.28 * cw;
                    is_u_full || is_u_fold || is_u_right
                })
                .map(|(i, _)| i)
                .min()
                .unwrap_or_else(|| panic!("{ch} ({px}px) missing lower cradle: {st:?}"));
            let inner_max = st
                .iter()
                .enumerate()
                .filter(|(_, s)| {
                    let (l, t, r, b) = bbox_down(s, h);
                    let is_tiny = (r - l) <= 0.16 * cw && (b - t) <= 0.16 * ch_h;
                    !is_tiny && l >= cl + 0.06 * cw && r <= cr - 0.06 * cw && b <= cb - 0.06 * ch_h
                })
                .map(|(i, _)| i)
                .max()
                .unwrap_or_else(|| panic!("{ch} ({px}px) missing inner strokes: {st:?}"));
            assert!(
                inner_max < cradle_min,
                "{ch} ({px}px): expected inner max ({inner_max}) < cradle min ({cradle_min}); strokes={st:?}"
            );
        }

        // 4. Symmetric middle-first: `小` and `少`.
        for ch in ['小', '少'] {
            let (h, st) = render_strokes(ch, px, side);
            let (cl, ct, cr, _cb) = glyph_bounds(&st, h);
            let cw = cr - cl;
            let (mid_idx, _) = st
                .iter()
                .enumerate()
                .find(|(_, s)| {
                    let (l, t, r, _b) = bbox_down(s, h);
                    let mcx = 0.5 * (l + r);
                    t <= ct + 0.15 * cw
                        && (cl + 0.34 * cw..=cl + 0.66 * cw).contains(&mcx)
                        && (r - l) <= 0.36 * cw
                })
                .unwrap_or_else(|| panic!("{ch} ({px}px) missing center stem: {st:?}"));
            let wing_min = st
                .iter()
                .enumerate()
                .filter(|(i, s)| {
                    if *i == mid_idx {
                        return false;
                    }
                    let (l, _t, r, _b) = bbox_down(s, h);
                    (r - l) <= 0.42 * cw
                })
                .map(|(i, _)| i)
                .min()
                .unwrap_or_else(|| panic!("{ch} ({px}px) missing wings: {st:?}"));
            assert!(
                mid_idx < wing_min,
                "{ch} ({px}px): expected center stem ({mid_idx}) before wings (min {wing_min}); strokes={st:?}"
            );
        }
    }

    // 5. Negative guards:
    // (a) Large 200x200 px square frame with an intentional 30 px (~15%) top opening stays 1 open stroke.
    let mut open_sq = RgbaImage::new(240, 240);
    for x in 20..=220 {
        if !(105..=135).contains(&x) {
            open_sq.put_pixel(x, 20, PEN);
        }
        open_sq.put_pixel(x, 220, PEN);
    }
    for y in 20..=220 {
        open_sq.put_pixel(20, y, PEN);
        open_sq.put_pixel(220, y, PEN);
    }
    let mut out_sq = Vec::new();
    trace_with_pen(
        &open_sq,
        36.0,
        Pen {
            diameter_mm: 0.35,
            compensation: Off,
        },
        &Cancellation::default(),
    )
    .unwrap()
    .write(&mut out_sq)
    .unwrap();
    let sq_doc: Value = serde_json::from_slice(&out_sq).unwrap();
    let sq_strokes = sq_doc["doc"]["objects"][0]["strokes"].as_array().unwrap();
    assert_eq!(
        sq_strokes.len(),
        1,
        "large square frame with intentional 30 px gap must stay 1 open stroke: {sq_strokes:?}"
    );

    // (b) Left-Right real Kai glyphs must NOT be misclassified by 0c `凵` or 0b `囗`.
    for ch in ['明', '林', '树', '但', '礼', '旧'] {
        let (h, st) = render_strokes(ch, 64.0, 96);
        let (cl, _ct, cr, _cb) = glyph_bounds(&st, h);
        let mid_x = 0.5 * (cl + cr);
        let first_cx = st[0].iter().map(|p| p[0]).sum::<f64>() / st[0].len() as f64;
        assert!(
            first_cx <= mid_x + 0.08 * (cr - cl),
            "{ch} (64px): first stroke should start in left radical, got cx={first_cx:.3} vs mid={mid_x:.3}; strokes={st:?}"
        );
    }

    // (c) Unpaired `竖折` (`└`) stays 1 unbroken stroke when there is no matching right-side `┐`:
    // first verify on a synthetic `匚` bitmap (separate top bar + unpaired `└` + inner cross),
    // then verify on real Kai `凶` (64px) whose lower `凵` cradle has an unpaired `└`.
    let mut fang_img = RgbaImage::new(128, 128);
    for x in 28..=100 {
        fang_img.put_pixel(x, 20, PEN);
    }
    for y in 28..=100 {
        fang_img.put_pixel(20, y, PEN);
    }
    for x in 20..=104 {
        fang_img.put_pixel(x, 100, PEN);
    }
    for i in 0..=40 {
        fang_img.put_pixel(44 + i, 38 + i, PEN);
        fang_img.put_pixel(84 - i, 38 + i, PEN);
    }
    let mut out_fang = Vec::new();
    trace_with_pen(
        &fang_img,
        24.0,
        Pen {
            diameter_mm: 0.35,
            compensation: Off,
        },
        &Cancellation::default(),
    )
    .unwrap()
    .write(&mut out_fang)
    .unwrap();
    let fang_doc: Value = serde_json::from_slice(&out_fang).unwrap();
    let fang_st: Vec<Vec<[f64; 2]>> = fang_doc["doc"]["objects"][0]["strokes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| {
            s["pts"]
                .as_array()
                .unwrap()
                .iter()
                .map(|p| [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()])
                .collect()
        })
        .collect();
    let (fl, ft, fr, fb) = glyph_bounds(&fang_st, 24.0);
    let (fw, fh) = (fr - fl, fb - ft);
    let has_synth_shuzhe = fang_st.iter().any(|s| {
        let (l, t, r, b) = bbox_down(s, 24.0);
        l <= fl + 0.16 * fw
            && (r - l) >= 0.78 * fw
            && (b - t) >= 0.65 * fh
            && t <= ft + 0.22 * fh
            && b >= fb - 0.12 * fh
    });
    assert!(
        has_synth_shuzhe,
        "synthetic unpaired `匚-└` must remain 1 unbroken stroke (Rule K2 requires paired `┐`): {fang_st:?}"
    );

    let (xh, xst) = render_strokes('凶', 64.0, 96);
    let (xcl, xct, xcr, xcb) = glyph_bounds(&xst, xh);
    let (xcw, xch) = (xcr - xcl, xcb - xct);
    let has_xiong_shuzhe = xst.iter().any(|s| {
        let (l, t, r, b) = bbox_down(s, xh);
        l <= xcl + 0.18 * xcw
            && (r - l) >= 0.72 * xcw
            && (b - t) >= 0.52 * xch
            && t <= xct + 0.45 * xch
            && b >= xcb - 0.22 * xch
    });
    assert!(
        has_xiong_shuzhe,
        "凶 (64px) must preserve unpaired `竖折` as 1 unbroken stroke: {xst:?}"
    );
}

#[test]
fn real_wenkai_zou_jian_li_jiu_follow_human_stroke_order() {
    use handwriting_core::writerstudio::{Compensation::Off, Pen, trace_with_pen};
    use std::path::Path;
    let cjk_path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/font_assets/霞鹜文楷.ttf");
    let cjk_bytes = std::fs::read(&cjk_path).expect("bundled CJK font");
    let font = fontdue::Font::from_bytes(cjk_bytes, fontdue::FontSettings::default()).unwrap();

    let render_text_strokes = |text: &str, px: f32, side_h: u32| -> (f64, Vec<Vec<[f64; 2]>>) {
        let glyphs: Vec<_> = text.chars().map(|ch| font.rasterize(ch, px)).collect();
        let gap = 24_i32;
        let total_w: i32 = glyphs.iter().map(|(m, _)| m.width as i32 + gap).sum();
        let side_w = (total_w.max(side_h as i32) + gap) as u32;
        let mut img = RgbaImage::new(side_w, side_h);
        let mut cur_x = ((side_w as i32 - total_w) / 2).max(12);
        for (m, bmp) in glyphs {
            let oy = ((side_h as i32 - m.height as i32) / 2).max(0);
            for y in 0..m.height {
                for x in 0..m.width {
                    let a = bmp[y * m.width + x];
                    if a >= 96 {
                        let ix = (cur_x + x as i32) as u32;
                        let iy = (oy + y as i32) as u32;
                        if ix < side_w && iy < side_h {
                            img.put_pixel(ix, iy, Rgba([28, 40, 68, a]));
                        }
                    }
                }
            }
            cur_x += m.width as i32 + gap;
        }
        let width_mm = side_w as f64 * 0.148;
        let height_mm = side_h as f64 * 0.148;
        let pen = Pen {
            diameter_mm: 0.35,
            compensation: Off,
        };
        let mut out = Vec::new();
        trace_with_pen(&img, width_mm, pen, &Cancellation::default())
            .unwrap()
            .write(&mut out)
            .unwrap();
        let doc: Value = serde_json::from_slice(&out).unwrap();
        let strokes = doc["doc"]["objects"][0]["strokes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| {
                s["pts"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|p| [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()])
                    .collect()
            })
            .collect();
        (height_mm, strokes)
    };
    let bbox_down = |pts: &[[f64; 2]], h: f64| -> (f64, f64, f64, f64) {
        pts.iter().fold(
            (
                f64::INFINITY,
                f64::INFINITY,
                f64::NEG_INFINITY,
                f64::NEG_INFINITY,
            ),
            |a, &[x, y]| {
                let yd = h - y;
                (a.0.min(x), a.1.min(yd), a.2.max(x), a.3.max(yd))
            },
        )
    };
    let glyph_bounds = |st: &[Vec<[f64; 2]>], h: f64| -> (f64, f64, f64, f64) {
        st.iter().fold(
            (
                f64::INFINITY,
                f64::INFINITY,
                f64::NEG_INFINITY,
                f64::NEG_INFINITY,
            ),
            |a, pts| {
                let b = bbox_down(pts, h);
                (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3))
            },
        )
    };

    // 1. `走` (`先外后内`): all outer `走` strokes precede all enclosed upper-right strokes.
    for (ch, px, side) in [
        ('赵', 64.0, 96),
        ('起', 64.0, 96),
        ('越', 64.0, 96),
        ('赵', 96.0, 140),
        ('起', 96.0, 140),
        ('超', 96.0, 140),
        ('越', 96.0, 140),
    ] {
        let (h, st) = render_text_strokes(&ch.to_string(), px, side);
        let (cl, ct, cr, cb) = glyph_bounds(&st, h);
        let (cw, ch_h) = (cr - cl, cb - ct);
        let mut zou_indices = Vec::new();
        let mut inner_indices = Vec::new();
        for (i, s) in st.iter().enumerate() {
            let (l, _t, r, b) = bbox_down(s, h);
            let is_inner = l >= cl + 0.44 * cw && b <= cb - 0.11 * ch_h;
            let is_outer_sweep =
                l <= cl + 0.36 * cw && r >= cr - 0.15 * cw && b >= ct + 0.85 * ch_h;
            let is_outer_left = r <= cl + 0.56 * cw;
            if is_outer_sweep || is_outer_left {
                zou_indices.push(i);
            } else if is_inner {
                inner_indices.push(i);
            }
        }
        assert!(
            !zou_indices.is_empty() && !inner_indices.is_empty(),
            "{ch} ({px}px) missing 走/inner partition: {st:?}"
        );
        let max_zou = *zou_indices.iter().max().unwrap();
        let min_inner = *inner_indices.iter().min().unwrap();
        assert!(
            max_zou < min_inner,
            "{ch} ({px}px): expected max(走)={max_zou} < min(inner)={min_inner}; strokes={st:?}"
        );
    }

    // 2. `廴` (`先内后外`): all inner strokes precede all outer `廴` strokes.
    for (ch, px, side) in [
        ('延', 64.0, 96),
        ('廷', 64.0, 96),
        ('建', 96.0, 140),
        ('延', 96.0, 140),
        ('廷', 96.0, 140),
    ] {
        let (h, st) = render_text_strokes(&ch.to_string(), px, side);
        let (cl, ct, cr, cb) = glyph_bounds(&st, h);
        let (cw, ch_h) = (cr - cl, cb - ct);
        let mut inner_indices = Vec::new();
        let mut jian_indices = Vec::new();
        for (i, s) in st.iter().enumerate() {
            let (l, t, r, b) = bbox_down(s, h);
            let is_jian_left = r <= cl + 0.38 * cw && b - t >= 0.45 * ch_h;
            let is_jian_sweep = l <= cl + 0.34 * cw
                && (r - l) >= 0.58 * cw
                && t >= ct + 0.58 * ch_h
                && b >= ct + 0.78 * ch_h;
            if is_jian_left || is_jian_sweep {
                jian_indices.push(i);
            } else if l >= cl + 0.30 * cw && b <= cb - 0.10 * ch_h {
                inner_indices.push(i);
            }
        }
        assert!(
            !inner_indices.is_empty() && !jian_indices.is_empty(),
            "{ch} ({px}px) missing inner/廴 partition: {st:?}"
        );
        let max_inner = *inner_indices.iter().max().unwrap();
        let min_jian = *jian_indices.iter().min().unwrap();
        assert!(
            max_inner < min_jian,
            "{ch} ({px}px): expected max(inner)={max_inner} < min(廴)={min_jian}; strokes={st:?}"
        );
    }

    // 3. `力` (`先横折钩后撇`) and `九` (`先撇后横折弯钩`).
    for (px, side) in [(64.0, 96), (96.0, 140)] {
        let (h, st_li) = render_text_strokes("力", px, side);
        let (cl, ct, cr, _cb) = glyph_bounds(&st_li, h);
        let (cw, ch_h) = (cr - cl, glyph_bounds(&st_li, h).3 - ct);
        let (l0, t0, r0, _b0) = bbox_down(&st_li[0], h);
        assert!(
            (r0 - l0) >= 0.72 * cw && r0 >= cr - 0.08 * cw && t0 >= ct + 0.14 * ch_h,
            "力 ({px}px): expected 横折钩 first, got {:?}",
            st_li
        );

        let (h, st_jiu) = render_text_strokes("九", px, side);
        let (cl, ct, cr, cb) = glyph_bounds(&st_jiu, h);
        let (cw, ch_h) = (cr - cl, cb - ct);
        let (l0, t0, r0, b0) = bbox_down(&st_jiu[0], h);
        assert!(
            l0 <= cl + 0.08 * cw
                && t0 <= ct + 0.06 * ch_h
                && b0 >= ct + 0.88 * ch_h
                && r0 <= cl + 0.60 * cw,
            "九 ({px}px): expected tall 撇 first, got {:?}",
            st_jiu
        );
        if st_jiu.len() == 3 {
            let (_l1, _t1, r1, b1) = bbox_down(&st_jiu[1], h);
            let (_l2, _t2, r2, b2) = bbox_down(&st_jiu[2], h);
            assert!(
                r1 <= r0 + 0.10 * cw
                    && b1 <= ct + 0.50 * ch_h
                    && r2 >= cr - 0.06 * cw
                    && b2 >= ct + 0.82 * ch_h,
                "九 ({px}px): expected 横左段 before 折弯钩, got {:?}",
                st_jiu
            );
        }
    }

    // Multi-char row check: `一九九 九力刀` keeps reading order and 力 starts with 横折钩.
    let (rh, rst) = render_text_strokes("九力刀", 64.0, 96);
    let (rcl, rct, rcr, rcb) = glyph_bounds(&rst, rh);
    let rcw = rcr - rcl;
    let rch = rcb - rct;
    let li_cell: Vec<&Vec<[f64; 2]>> = rst
        .iter()
        .filter(|s| {
            let (l, _, r, _) = bbox_down(s, rh);
            let cx = 0.5 * (l + r);
            cx >= rcl + 0.32 * rcw && cx <= rcl + 0.72 * rcw
        })
        .collect();
    assert!(
        li_cell.len() >= 3,
        "missing split 力 strokes in 九力刀: {li_cell:?}"
    );
    let (ll, lt, lr, lb) = bbox_down(li_cell[0], rh);
    let (_, _, _, l1b) = bbox_down(li_cell[1], rh);
    let (_, l2t, _, _) = bbox_down(li_cell[2], rh);
    assert!(
        (lr - ll) >= 0.14 * rcw
            && lt >= rct + 0.14 * rch
            && lb <= rct + 0.48 * rch
            && l1b >= rct + 0.70 * rch
            && l2t <= rct + 0.08 * rch,
        "九力刀: expected 力 cell order [横, 折钩, 撇], got {li_cell:?}"
    );

    // 4. Negative controls: `但`/`仁` write `亻` before `旦`/`二`; `运`/`达` keep inner before `辶`.
    for (ch, px, side) in [
        ('但', 64.0, 96),
        ('仁', 64.0, 96),
        ('但', 96.0, 140),
        ('仁', 96.0, 140),
    ] {
        let (h, st) = render_text_strokes(&ch.to_string(), px, side);
        let (cl, _ct, cr, _cb) = glyph_bounds(&st, h);
        let cw = cr - cl;
        let (_l0, _t0, r0, _b0) = bbox_down(&st[0], h);
        assert!(
            r0 <= cl + 0.38 * cw,
            "{ch} ({px}px): expected 亻 radical first, got {:?}",
            st
        );
    }
    for (ch, px, side) in [
        ('运', 64.0, 96),
        ('达', 64.0, 96),
        ('运', 96.0, 140),
        ('达', 96.0, 140),
    ] {
        let (h, st) = render_text_strokes(&ch.to_string(), px, side);
        let (cl, ct, cr, cb) = glyph_bounds(&st, h);
        let (cw, ch_h) = (cr - cl, cb - ct);
        let min_sweep = st
            .iter()
            .enumerate()
            .filter(|(_, s)| {
                let (l, t, r, b) = bbox_down(s, h);
                let is_sweep = l <= cl + 0.34 * cw
                    && (r - l) >= 0.58 * cw
                    && t >= ct + 0.58 * ch_h
                    && b >= ct + 0.78 * ch_h;
                let is_l_cradle = l <= cl + 0.28 * cw
                    && (r - l) >= 0.58 * cw
                    && (b - t) >= 0.42 * ch_h
                    && b >= ct + 0.78 * ch_h;
                is_sweep || is_l_cradle
            })
            .map(|(i, _)| i)
            .min()
            .unwrap_or_else(|| panic!("{ch} ({px}px) missing bottom sweep: {st:?}"));
        let max_inner = st
            .iter()
            .enumerate()
            .filter(|(_, s)| {
                let (l, _t, _r, b) = bbox_down(s, h);
                l >= cl + 0.28 * cw && b <= cb - 0.12 * ch_h
            })
            .map(|(i, _)| i)
            .max()
            .unwrap_or_else(|| panic!("{ch} ({px}px) missing inner core: {st:?}"));
        assert!(
            max_inner < min_sweep,
            "{ch} ({px}px): expected inner ({max_inner}) before 辶 sweep ({min_sweep}); strokes={st:?}"
        );
    }

    // Extra negative controls from audit: simple 2-3 stroke glyphs trace cleanly and
    // left-right radicals (`明`/`好`/`打`/`河`/`林`) begin with their left component.
    for ch in ['刀', '万', '方', '七', '几', '丸', '叉', '又', '大'] {
        let (_h, st) = render_text_strokes(&ch.to_string(), 96.0, 140);
        assert!(
            st.len() >= 2 && st.iter().all(|s| s.len() >= 2),
            "{ch} (96px): unexpected degenerate strokes: {st:?}"
        );
    }
    // Rule 1 now calls mark_canonical, so left-right glyphs keep their left component first
    // even when raw trace travel would favor starting from the right side (e.g., `明` 96px).
    for (ch, px, side) in [
        ('明', 64.0, 96),
        ('好', 64.0, 96),
        ('打', 64.0, 96),
        ('河', 64.0, 96),
        ('林', 64.0, 96),
        ('明', 96.0, 140),
        ('好', 96.0, 140),
        ('打', 96.0, 140),
        ('河', 96.0, 140),
        ('林', 96.0, 140),
    ] {
        let (h, st) = render_text_strokes(&ch.to_string(), px, side);
        assert!(
            st.len() >= 4 && st.iter().all(|s| s.len() >= 2),
            "{ch} ({px}px): unexpected degenerate strokes: {st:?}"
        );
        let (cl, _ct, cr, _cb) = glyph_bounds(&st, h);
        let cw = cr - cl;
        let split_x = cl + if ch == '河' { 0.34 } else { 0.48 } * cw;
        let cxs: Vec<f64> = st
            .iter()
            .map(|s| s.iter().map(|p| p[0]).sum::<f64>() / s.len() as f64)
            .collect();
        assert!(
            cxs[0] < split_x,
            "{ch} ({px}px): expected first stroke in left radical (< {split_x:.2}); cxs={cxs:?}"
        );
        // On the tiny `side=96` single-glyph canvas, `好 (64px)` bridges `女` and `子` within
        // the 0.21 mm conservative merge grid (unlike A5 64px manuscript scale); all other 9
        // cases (including `河` 64px/96px) finish every left stroke before any right stroke.
        if !(ch == '好' && px == 64.0) {
            let max_left = cxs
                .iter()
                .enumerate()
                .filter(|(_, cx)| **cx < split_x)
                .map(|(i, _)| i)
                .max()
                .unwrap();
            let min_right = cxs
                .iter()
                .enumerate()
                .filter(|(_, cx)| **cx > split_x)
                .map(|(i, _)| i)
                .min()
                .unwrap();
            assert!(
                *cxs.last().unwrap() > split_x && max_left < min_right,
                "{ch} ({px}px): expected all left strokes (< {split_x:.2}) before right strokes; cxs={cxs:?}"
            );
        }
    }
}

#[test]
fn real_wenkai_ma_shu_bing_tong_avoid_junction_hijack() {
    use handwriting_core::writerstudio::{Compensation::Off, Pen, trace_with_pen};
    use std::path::Path;

    let cjk_path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/font_assets/霞鹜文楷.ttf");
    let cjk_bytes = std::fs::read(&cjk_path).expect("bundled CJK font");
    let font = fontdue::Font::from_bytes(cjk_bytes, fontdue::FontSettings::default()).unwrap();

    let render_char_strokes = |ch: char, px: f32, side_h: u32| -> Vec<Vec<[f64; 2]>> {
        let (m, bmp) = font.rasterize(ch, px);
        let gap = 24_i32;
        let total_w = m.width as i32 + gap;
        let side_w = (total_w.max(side_h as i32) + gap) as u32;
        let mut img = RgbaImage::new(side_w, side_h);
        let cur_x = ((side_w as i32 - total_w) / 2).max(12);
        let oy = ((side_h as i32 - m.height as i32) / 2).max(0);
        for y in 0..m.height {
            for x in 0..m.width {
                let a = bmp[y * m.width + x];
                if a >= 96 {
                    img.put_pixel(
                        (cur_x + x as i32) as u32,
                        (oy + y as i32) as u32,
                        Rgba([28, 40, 68, a]),
                    );
                }
            }
        }
        let width_mm = side_w as f64 * 0.148;
        let height_mm = side_h as f64 * 0.148;
        let pen = Pen {
            diameter_mm: 0.35,
            compensation: Off,
        };
        let mut out = Vec::new();
        trace_with_pen(&img, width_mm, pen, &Cancellation::default())
            .unwrap()
            .write(&mut out)
            .unwrap();
        let doc: Value = serde_json::from_slice(&out).unwrap();
        doc["doc"]["objects"][0]["strokes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| {
                s["pts"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|p| [p[0].as_f64().unwrap(), height_mm - p[1].as_f64().unwrap()])
                    .collect()
            })
            .filter(|pts: &Vec<[f64; 2]>| pts.len() >= 2)
            .collect()
    };

    for (px, side_h) in [(64.0_f32, 96_u32), (80.0_f32, 120_u32)] {
        for ch in [
            '马', '书', '母', '承', '阅', '病', '痛', '同', '断', '由', '追', '眼', '绝', '食',
            '房', '度', '漏', '银',
        ] {
            let strokes = render_char_strokes(ch, px, side_h);
            assert!(!strokes.is_empty(), "{ch} ({px}px) produced zero strokes");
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
                let ([x0, y0], [x1, y1]) = (pts[0], *pts.last().unwrap());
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
                    "{ch} ({px}px) stroke #{idx} climbs upward: dx={dx:.2} dy={dy_down:.2} arc={arc:.2} pts={pts:?}"
                );
                if matches!(ch, '马' | '书') && y0 <= c_top + 2.5 && arc >= 8.0 {
                    assert!(
                        x1 > c_left + 0.35 * cw,
                        "{ch} ({px}px) top stroke #{idx} hijacks shelf backwards: x1={x1:.2} c_left={c_left:.2} cw={cw:.2}"
                    );
                }
            }
        }
    }
}

#[test]
fn rule_0h_roof_enclosures_real_font_order() {
    use handwriting_core::writerstudio::{Compensation::Off, Pen, trace_with_pen};
    use std::path::Path;

    let font_path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/font_assets/霞鹜文楷.ttf");
    let font_bytes = std::fs::read(&font_path).expect("LXGW WenKai font available");
    let font = fontdue::Font::from_bytes(font_bytes, fontdue::FontSettings::default()).unwrap();
    let norm = |strokes: &[Vec<[f64; 2]>]| -> Vec<[f64; 4]> {
        let cl = strokes
            .iter()
            .flat_map(|s| s.iter())
            .map(|p| p[0])
            .fold(f64::INFINITY, f64::min);
        let cr = strokes
            .iter()
            .flat_map(|s| s.iter())
            .map(|p| p[0])
            .fold(f64::NEG_INFINITY, f64::max);
        let ct = strokes
            .iter()
            .flat_map(|s| s.iter())
            .map(|p| p[1])
            .fold(f64::INFINITY, f64::min);
        let cb = strokes
            .iter()
            .flat_map(|s| s.iter())
            .map(|p| p[1])
            .fold(f64::NEG_INFINITY, f64::max);
        let (cw, ch) = ((cr - cl).max(0.01), (cb - ct).max(0.01));
        strokes
            .iter()
            .map(|s| {
                let l = s.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min);
                let r = s.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max);
                let t = s.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min);
                let b = s.iter().map(|p| p[1]).fold(f64::NEG_INFINITY, f64::max);
                [(l - cl) / cw, (t - ct) / ch, (r - cl) / cw, (b - ct) / ch]
            })
            .collect()
    };
    let render_char = |ch: char, px: f32, side_h: u32| -> Vec<Vec<[f64; 2]>> {
        let (m, bmp) = font.rasterize(ch, px);
        let gap = 24_i32;
        let total_w = m.width as i32 + gap;
        let side_w = (total_w.max(side_h as i32) + gap) as u32;
        let mut img = RgbaImage::new(side_w, side_h);
        let cur_x = ((side_w as i32 - total_w) / 2).max(12);
        let oy = ((side_h as i32 - m.height as i32) / 2).max(0);
        for y in 0..m.height {
            for x in 0..m.width {
                let a = bmp[y * m.width + x];
                if a >= 96 {
                    img.put_pixel(
                        (cur_x + x as i32) as u32,
                        (oy + y as i32) as u32,
                        Rgba([28, 40, 68, a]),
                    );
                }
            }
        }
        let width_mm = side_w as f64 * 0.148;
        let height_mm = side_h as f64 * 0.148;
        let pen = Pen {
            diameter_mm: 0.35,
            compensation: Off,
        };
        let mut out = Vec::new();
        trace_with_pen(&img, width_mm, pen, &Cancellation::default())
            .unwrap()
            .write(&mut out)
            .unwrap();
        let doc: Value = serde_json::from_slice(&out).unwrap();
        doc["doc"]["objects"][0]["strokes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| {
                s["pts"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|p| [p[0].as_f64().unwrap(), height_mm - p[1].as_f64().unwrap()])
                    .collect()
            })
            .filter(|pts: &Vec<[f64; 2]>| pts.len() >= 2)
            .collect()
    };

    for (ch, px, side_h, kind) in [
        ('定', 64.0f32, 96_u32, "bao"),
        ('家', 64.0f32, 96_u32, "bao"),
        ('军', 64.0f32, 96_u32, "mi"),
        ('宝', 80.0f32, 120_u32, "bao"),
        ('空', 80.0f32, 120_u32, "bao"),
        // `雷 (64px)` on the tiny `side_h=96` single-glyph canvas fuses left-drop+bar+hook into one stroke.
        ('雷', 80.0f32, 120_u32, "yu"),
        ('雪', 80.0f32, 120_u32, "yu"),
    ] {
        let boxes = norm(&render_char(ch, px, side_h));
        match kind {
            "bao" => {
                let crown = boxes[0];
                let left = boxes[1];
                assert!(
                    crown[1] <= 0.05
                        && crown[3] <= 0.22
                        && (0.36..=0.64).contains(&(0.5 * (crown[0] + crown[2]))),
                    "{ch} ({px}px) crown must be #0, got {crown:?}"
                );
                assert!(
                    left[0] <= 0.19 && left[2] <= 0.28 && left[3] <= 0.50,
                    "{ch} ({px}px) left drop must be #1, got {left:?}; boxes={:?}",
                    &boxes[..boxes.len().min(6)]
                );
                assert!(
                    boxes[2][0] <= 0.30 && boxes[2][2] >= 0.78 && boxes[2][3] <= 0.49,
                    "{ch} ({px}px) roof bar must be #2, got {:?}",
                    &boxes[..boxes.len().min(5)]
                );
                if ch == '空' {
                    let pie_i = boxes
                        .iter()
                        .position(|b| b[0] <= 0.22 && b[2] <= 0.46 && b[1] >= 0.20 && b[3] <= 0.66)
                        .expect("空 八 pie");
                    let na_i = boxes
                        .iter()
                        .position(|b| b[0] >= 0.56 && b[1] >= 0.20 && b[3] <= 0.56)
                        .expect("空 八 na");
                    let gong_i = boxes
                        .iter()
                        .position(|b| b[1] >= 0.58 && b[2] - b[0] >= 0.45)
                        .expect("空 工 bar");
                    assert!(
                        pie_i < na_i && na_i < gong_i,
                        "空 ({px}px) expected 八 pie ({pie_i}) < 八 na ({na_i}) < 工 ({gong_i})"
                    );
                }
            }
            "mi" => {
                let left = boxes[0];
                assert!(
                    left[0] <= 0.19 && left[2] <= 0.28 && left[1] <= 0.22 && left[3] <= 0.35,
                    "{ch} ({px}px) 冖 left drop must be #0, got {left:?}"
                );
                assert!(
                    boxes[1][0] <= 0.30 && boxes[1][2] >= 0.78 && boxes[1][3] <= 0.49,
                    "{ch} ({px}px) 冖 roof bar must be #1, got {:?}",
                    &boxes[..boxes.len().min(4)]
                );
            }
            "yu" => {
                let top = boxes[0];
                let left = boxes[1];
                assert!(
                    top[1] <= 0.06 && top[3] <= 0.12 && top[2] - top[0] >= 0.48,
                    "{ch} ({px}px) 雨 top bar must be #0, got {top:?}"
                );
                assert!(
                    left[0] <= 0.20
                        && left[2] <= 0.28
                        && left[3] <= 0.49
                        && left[3] - left[1] >= 0.12,
                    "{ch} ({px}px) 雨 left drop must be #1, got {left:?}; boxes={:?}",
                    &boxes[..boxes.len().min(7)]
                );
                assert!(
                    boxes[2][1] >= 0.07 && boxes[2][3] <= 0.49 && boxes[2][2] >= 0.86,
                    "{ch} ({px}px) 雨 canopy bar must be #2, got {:?}",
                    &boxes[..boxes.len().min(5)]
                );
                let stem_i = boxes
                    .iter()
                    .enumerate()
                    .skip(3)
                    .find(|(_, b)| {
                        let cx = 0.5 * (b[0] + b[2]);
                        (0.38..=0.64).contains(&cx)
                            && (b[3] - b[1]) >= 1.4 * (b[2] - b[0]).max(0.01)
                            && b[1] <= 0.20
                    })
                    .map(|(i, _)| i)
                    .expect("雨 center stem");
                let first_dot_i = boxes
                    .iter()
                    .enumerate()
                    .skip(3)
                    .find(|(_, b)| {
                        b[1] >= 0.18 && b[3] <= 0.50 && b[2] - b[0] <= 0.30 && b[3] - b[1] <= 0.18
                    })
                    .map(|(i, _)| i)
                    .expect("雨 dots");
                assert!(
                    stem_i < first_dot_i,
                    "{ch} ({px}px) expected 雨 stem ({stem_i}) before dots ({first_dot_i})"
                );
            }
            _ => unreachable!(),
        }
    }
}

#[test]
fn rule_0i_ge_diagonal_hook_real_font_order() {
    use handwriting_core::writerstudio::{Compensation::Off, Pen, trace_with_pen};
    use std::path::Path;

    let font_path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/font_assets/霞鹜文楷.ttf");
    let font_bytes = std::fs::read(&font_path).expect("LXGW WenKai font available");
    let font = fontdue::Font::from_bytes(font_bytes, fontdue::FontSettings::default()).unwrap();
    let render_char = |ch: char, px: f32, side_h: u32| -> Vec<Vec<[f64; 2]>> {
        let (m, bmp) = font.rasterize(ch, px);
        let gap = 24_i32;
        let total_w = m.width as i32 + gap;
        let side_w = (total_w.max(side_h as i32) + gap) as u32;
        let mut img = RgbaImage::new(side_w, side_h);
        let cur_x = ((side_w as i32 - total_w) / 2).max(12);
        let oy = ((side_h as i32 - m.height as i32) / 2).max(0);
        for y in 0..m.height {
            for x in 0..m.width {
                let a = bmp[y * m.width + x];
                if a >= 96 {
                    img.put_pixel(
                        (cur_x + x as i32) as u32,
                        (oy + y as i32) as u32,
                        Rgba([28, 40, 68, a]),
                    );
                }
            }
        }
        let width_mm = side_w as f64 * 0.148;
        let height_mm = side_h as f64 * 0.148;
        let pen = Pen {
            diameter_mm: 0.35,
            compensation: Off,
        };
        let mut out = Vec::new();
        trace_with_pen(&img, width_mm, pen, &Cancellation::default())
            .unwrap()
            .write(&mut out)
            .unwrap();
        let doc: Value = serde_json::from_slice(&out).unwrap();
        doc["doc"]["objects"][0]["strokes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| {
                s["pts"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|p| [p[0].as_f64().unwrap(), height_mm - p[1].as_f64().unwrap()])
                    .collect()
            })
            .filter(|pts: &Vec<[f64; 2]>| pts.len() >= 2)
            .collect()
    };

    for (ch, px, side_h, has_pie) in [
        ('弋', 64.0f32, 96_u32, false),
        ('戈', 64.0f32, 96_u32, true),
        ('式', 64.0f32, 96_u32, false),
        ('弋', 80.0f32, 120_u32, false),
        ('戈', 80.0f32, 120_u32, true),
        ('式', 80.0f32, 120_u32, false),
        ('武', 80.0f32, 120_u32, false),
        ('戊', 80.0f32, 120_u32, true),
        ('戒', 80.0f32, 120_u32, true),
        ('战', 80.0f32, 120_u32, true),
        ('或', 80.0f32, 120_u32, true),
    ] {
        let sts = render_char(ch, px, side_h);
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
        let (cw, ch_h) = ((cr - cl).max(0.01), (cb - ct).max(0.01));
        let last = sts.last().unwrap();
        let lt = (last.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min) - ct) / ch_h;
        let lb = (last.iter().map(|p| p[1]).fold(f64::NEG_INFINITY, f64::max) - ct) / ch_h;
        let ll = (last.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min) - cl) / cw;
        assert!(
            ll >= 0.46 && lt <= 0.25 && lb <= 0.38,
            "{ch} ({px}px) expected top-right dot last, got l={ll:.2} t={lt:.2} b={lb:.2}"
        );
        let hook_i = sts
            .iter()
            .position(|s| {
                let l = (s.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min) - cl) / cw;
                let r = (s.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max) - cl) / cw;
                let t = (s.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min) - ct) / ch_h;
                let b = (s.iter().map(|p| p[1]).fold(f64::NEG_INFINITY, f64::max) - ct) / ch_h;
                let p1y = (s.last().unwrap()[1] - ct) / ch_h;
                t <= 0.18 && b >= 0.85 && r >= 0.90 && (0.24..=0.68).contains(&l) && p1y < b - 0.10
            })
            .unwrap_or_else(|| panic!("{ch} ({px}px) missing 斜钩"));
        assert!(
            hook_i > 0 && hook_i < sts.len() - 1,
            "{ch} ({px}px) 斜钩 must follow core and precede dot; hook_i={hook_i}/{}",
            sts.len()
        );
        if has_pie {
            let pie_ok = sts[hook_i + 1..sts.len() - 1].iter().any(|s| {
                let p0 = s[0];
                let p1 = *s.last().unwrap();
                p1[0] < p0[0] - 0.10 * cw && p1[1] > p0[1] + 0.15 * ch_h
            });
            assert!(
                pie_ok,
                "{ch} ({px}px) expected down-left 斜撇 between 斜钩 ({hook_i}) and final dot ({})",
                sts.len() - 1
            );
        }
    }

    // `DI_HOOK` real-font order: `氏`/`纸` end on `斜钩`; `低` ends on the single bottom dot.
    for (ch, px, side_h, has_dot) in [
        ('氏', 64.0f32, 96_u32, false),
        ('低', 64.0f32, 96_u32, true),
        ('氏', 80.0f32, 120_u32, false),
        ('纸', 80.0f32, 120_u32, false),
    ] {
        let sts = render_char(ch, px, side_h);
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
        let (cw, ch_h) = ((cr - cl).max(0.01), (cb - ct).max(0.01));
        let hook_i = sts
            .iter()
            .position(|s| {
                let l = (s.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min) - cl) / cw;
                let r = (s.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max) - cl) / cw;
                let t = (s.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min) - ct) / ch_h;
                let b = (s.iter().map(|p| p[1]).fold(f64::NEG_INFINITY, f64::max) - ct) / ch_h;
                let p1y = (s.last().unwrap()[1] - ct) / ch_h;
                t <= 0.18 && b >= 0.85 && r >= 0.90 && (0.24..=0.68).contains(&l) && p1y < b - 0.10
            })
            .unwrap_or_else(|| panic!("{ch} ({px}px) missing 斜钩"));
        if has_dot {
            let last = sts.last().unwrap();
            let lt = (last.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min) - ct) / ch_h;
            let lr = (last.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max) - cl) / cw;
            assert!(
                lt >= 0.68 && lr <= 0.86,
                "{ch} ({px}px) expected bottom dot last, got t={lt:.2} r={lr:.2}"
            );
            assert!(
                hook_i > 0 && hook_i == sts.len() - 2,
                "{ch} ({px}px) 斜钩 must be second-to-last before bottom dot; hook_i={hook_i}/{}",
                sts.len()
            );
        } else {
            assert!(
                hook_i > 0 && hook_i == sts.len() - 1,
                "{ch} ({px}px) 斜钩 must be final stroke; hook_i={hook_i}/{}",
                sts.len()
            );
        }
    }

    // Negative real-font guards: `横斜钩` (`凤`/`凡`) exceeds `Rule 0i`'s `0.22*cw` top-shelf cap
    // (`凤` 64/80px and `凡` 64px also keep `横斜钩` ahead of their inner stroke).
    for (ch, px, side_h, check_before_last) in [
        ('凤', 64.0f32, 96_u32, true),
        ('凡', 64.0f32, 96_u32, true),
        ('凤', 80.0f32, 120_u32, true),
        ('凡', 80.0f32, 120_u32, false),
    ] {
        let sts = render_char(ch, px, side_h);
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
        let (cw, ch_h) = ((cr - cl).max(0.01), (cb - ct).max(0.01));
        let outer_i = sts
            .iter()
            .position(|s| {
                let r = (s.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max) - cl) / cw;
                let t = (s.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min) - ct) / ch_h;
                let b = (s.iter().map(|p| p[1]).fold(f64::NEG_INFINITY, f64::max) - ct) / ch_h;
                t <= 0.15 && b >= 0.85 && r >= 0.90
            })
            .unwrap_or_else(|| panic!("{ch} ({px}px) missing 横斜钩"));
        let outer = &sts[outer_i];
        let ol = outer.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min);
        let ot = outer.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min);
        let up_max_x = outer
            .iter()
            .filter(|p| p[1] <= ot + 0.18 * ch_h)
            .map(|p| p[0])
            .fold(ol, f64::max);
        assert!(
            up_max_x - ol > 0.22 * cw,
            "{ch} ({px}px) expected top shelf > 0.22*cw, got {:.3}*cw",
            (up_max_x - ol) / cw
        );
        if check_before_last {
            assert!(
                outer_i < sts.len() - 1,
                "{ch} ({px}px) 横斜钩 must precede inner stroke; outer_i={outer_i}/{}",
                sts.len()
            );
        }
    }
}

#[test]
fn rule_0j_min_and_xin_real_font_order() {
    use handwriting_core::writerstudio::{Compensation::Off, Pen, trace_with_pen};
    use image::{Rgba, RgbaImage};
    use serde_json::Value;

    let font_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/font_assets/霞鹜文楷.ttf");
    let font_bytes = std::fs::read(&font_path).expect("LXGW WenKai font available");
    let font = fontdue::Font::from_bytes(font_bytes.as_slice(), fontdue::FontSettings::default())
        .expect("parse LXGW WenKai");
    let render_char = |ch: char, px: f32, side_h: u32| -> Vec<Vec<[f64; 2]>> {
        let side_w = side_h;
        let (metrics, bitmap) = font.rasterize(ch, px);
        let mut img = RgbaImage::from_pixel(side_w, side_h, Rgba([0, 0, 0, 0]));
        let ox = (side_w as i32 - metrics.width as i32) / 2;
        let oy = (side_h as i32 - metrics.height as i32) / 2;
        for y in 0..metrics.height {
            for x in 0..metrics.width {
                let a = bitmap[y * metrics.width + x];
                if a > 0 {
                    img.put_pixel(
                        (ox + x as i32) as u32,
                        (oy + y as i32) as u32,
                        Rgba([28, 40, 68, a]),
                    );
                }
            }
        }
        let width_mm = side_w as f64 * 0.148;
        let height_mm = side_h as f64 * 0.148;
        let pen = Pen {
            diameter_mm: 0.35,
            compensation: Off,
        };
        let mut out = Vec::new();
        trace_with_pen(&img, width_mm, pen, &Cancellation::default())
            .unwrap()
            .write(&mut out)
            .unwrap();
        let doc: Value = serde_json::from_slice(&out).unwrap();
        doc["doc"]["objects"][0]["strokes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| {
                s["pts"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|p| [p[0].as_f64().unwrap(), height_mm - p[1].as_f64().unwrap()])
                    .collect()
            })
            .filter(|pts: &Vec<[f64; 2]>| pts.len() >= 2)
            .collect()
    };
    let box_of = |sts: &[Vec<[f64; 2]>]| {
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
        (cl, ct, (cr - cl).max(0.01), (cb - ct).max(0.01))
    };

    // Compound `皿字底`: base bar last and inner stems strictly left-to-right.
    for (ch, px, side_h) in [
        ('盒', 64.0f32, 96_u32),
        ('盖', 64.0f32, 96_u32),
        ('监', 64.0f32, 96_u32),
        ('盒', 80.0f32, 120_u32),
        ('监', 80.0f32, 120_u32),
        ('孟', 80.0f32, 120_u32),
    ] {
        let sts = render_char(ch, px, side_h);
        let (cl, ct, cw, ch_h) = box_of(&sts);
        let last = sts.last().unwrap();
        let lt = (last.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min) - ct) / ch_h;
        let lw = (last.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max)
            - last.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min))
            / cw;
        assert!(
            lw >= 0.72 && lt >= 0.84,
            "{ch} ({px}px) expected wide 皿 base bar last, got w={lw:.2} t={lt:.2}"
        );
        let mut right_walls = Vec::new();
        let mut non_rw_stems: Vec<(usize, f64)> = Vec::new();
        for (i, s) in sts.iter().enumerate() {
            let l = (s.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min) - cl) / cw;
            let r = (s.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max) - cl) / cw;
            let t = (s.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min) - ct) / ch_h;
            let b = (s.iter().map(|p| p[1]).fold(f64::NEG_INFINITY, f64::max) - ct) / ch_h;
            if r - l <= 0.14 && t >= 0.55 && b >= 0.86 && b - t >= 0.14 {
                let cx = 0.5 * (l + r);
                if cx >= 0.70 {
                    right_walls.push((i, cx));
                } else if cx <= 0.68 {
                    non_rw_stems.push((i, cx));
                }
            }
        }
        assert!(
            non_rw_stems.len() >= 2,
            "{ch} ({px}px) expected >=2 non-right-wall 皿 stems, got {non_rw_stems:?} (right_walls={right_walls:?})"
        );
        for w in non_rw_stems.windows(2) {
            assert!(
                w[0].1 < w[1].1,
                "{ch} ({px}px) 皿 stems must be ordered left-to-right, got {non_rw_stems:?}"
            );
        }
        if let Some(&(rw_idx, _)) = right_walls.first() {
            assert!(
                rw_idx < non_rw_stems[non_rw_stems.len() - 2].0,
                "{ch} ({px}px) split right wall ({rw_idx}) must precede inner stems {non_rw_stems:?}"
            );
            if non_rw_stems.len() == 3 {
                assert!(
                    non_rw_stems[0].0 < rw_idx,
                    "{ch} ({px}px) left stem ({}) must precede split right wall ({rw_idx})",
                    non_rw_stems[0].0
                );
            }
        }
    }

    // `心字底` on direct `trace_with_pen` (`0.148 mm/px`): `念`/`怨` emit left dot -> 卧钩 -> dot(s).
    for (ch, px, side_h) in [('念', 80.0f32, 120_u32), ('怨', 80.0f32, 120_u32)] {
        let sts = render_char(ch, px, side_h);
        let (cl, ct, cw, ch_h) = box_of(&sts);
        let hook_i = sts
            .iter()
            .position(|s| {
                let l = (s.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min) - cl) / cw;
                let r = (s.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max) - cl) / cw;
                let b = (s.iter().map(|p| p[1]).fold(f64::NEG_INFINITY, f64::max) - ct) / ch_h;
                b >= 0.90 && r - l >= 0.44 && r - l <= 0.82 && l <= 0.42 && r >= 0.64
            })
            .unwrap_or_else(|| panic!("{ch} ({px}px) missing 卧钩"));
        let prev = &sts[hook_i - 1];
        let pl = (prev.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min) - cl) / cw;
        let pt = (prev.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min) - ct) / ch_h;
        assert!(
            pl <= 0.18 && pt >= 0.50,
            "{ch} ({px}px) expected left dot immediately before 卧钩, got l={pl:.2} t={pt:.2}"
        );
        assert!(
            hook_i < sts.len() - 1,
            "{ch} ({px}px) expected dot(s) after 卧钩; hook_i={hook_i}/{}",
            sts.len()
        );
    }

    // Full `writerstudio::generate` pipeline (`100 mm / 1000 px = 0.100 mm/px`, `LayoutStyle::Homework`):
    // `心`, `念`, `怨`, and `忠` all emit left dot -> 卧钩 -> mid/right dot(s) at 80px.
    {
        use handwriting_core::{
            FontBook, LayoutStyle, Limits, Parameters, RenderRequest,
            writerstudio::{self, Mode, Options},
        };
        let fonts = FontBook::new(font_bytes.as_slice(), &[]).expect("parse LXGW WenKai");
        let opts = Options {
            width_mm: 100.0,
            pen_mm: 0.35,
            mode: Mode::Hybrid,
            compensation: Off,
            dot_dab: false,
            page: None,
        };
        let chars = ['心', '念', '怨', '忠'];
        let req = RenderRequest {
            text: "心\n---\n念\n---\n怨\n---\n忠".to_owned(),
            fonts,
            params: Parameters {
                width: Some(1000),
                height: Some(600),
                left_margin: 60.0,
                right_margin: 60.0,
                top_margin: 72.0,
                bottom_margin: 60.0,
                font_size: 80.0,
                line_spacing: 152.0,
                layout_style: LayoutStyle::Homework,
                seed: 7,
                preview: false,
                strikethrough_probability: 0.0,
                ..Parameters::default()
            },
            limits: Limits::default(),
            background: None,
            extra_backgrounds: vec![],
        };
        let book = writerstudio::generate(&req, opts, &Cancellation::default(), |_| Ok(()))
            .expect("generate 心/念/怨/忠 pages");
        let mut buf = Vec::new();
        book.write_plotter_json(&mut buf, &Cancellation::default())
            .expect("serialize plotter json");
        let parsed: Value = serde_json::from_slice(&buf).expect("parse plotter json");
        let pages = parsed["pages"].as_array().expect("pages array");
        assert_eq!(pages.len(), chars.len());
        for (&ch, page) in chars.iter().zip(pages.iter()) {
            let sts: Vec<Vec<[f64; 2]>> = page["blocks"]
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
                .collect();
            let (cl, ct, cw, ch_h) = box_of(&sts);
            let hook_i = sts
                .iter()
                .position(|s| {
                    let l = (s.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min) - cl) / cw;
                    let r = (s.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max) - cl) / cw;
                    let b = (s.iter().map(|p| p[1]).fold(f64::NEG_INFINITY, f64::max) - ct) / ch_h;
                    b >= 0.90 && r - l >= 0.44 && r - l <= 0.82 && l <= 0.42 && r >= 0.64
                })
                .unwrap_or_else(|| panic!("{ch} (80px full pipeline) missing 卧钩"));
            assert!(
                hook_i >= 1,
                "{ch} (80px full pipeline) 卧钩 cannot be first stroke"
            );
            let prev = &sts[hook_i - 1];
            let pl = (prev.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min) - cl) / cw;
            let pt = (prev.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min) - ct) / ch_h;
            assert!(
                pl <= 0.20 && pt >= 0.45,
                "{ch} (80px full pipeline) expected left dot immediately before 卧钩, got l={pl:.2} t={pt:.2}"
            );
            assert!(
                hook_i < sts.len() - 1,
                "{ch} (80px full pipeline) expected dot(s) after 卧钩; hook_i={hook_i}/{}",
                sts.len()
            );
            let hr = (sts[hook_i]
                .iter()
                .map(|p| p[0])
                .fold(f64::NEG_INFINITY, f64::max)
                - cl)
                / cw;
            let tail_dots: Vec<f64> = sts[hook_i + 1..]
                .iter()
                .enumerate()
                .filter_map(|(k, s)| {
                    let l = (s.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min) - cl) / cw;
                    let r = (s.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max) - cl) / cw;
                    let is_hook_tip = k == 0 && l >= hr - 0.15 && r <= hr + 0.04 && (r - l) <= 0.14;
                    (!is_hook_tip).then_some(0.5 * (l + r))
                })
                .collect();
            for w in tail_dots.windows(2) {
                assert!(
                    w[0] <= w[1],
                    "{ch} (80px full pipeline) trailing dots after 卧钩 must run left-to-right (mid -> right), got {tail_dots:?}"
                );
            }
        }
    }

    // Negative controls: `四` & `田` stay properly conserved without triggering `Rule 0j-1`.
    for (ch, px, side_h) in [('四', 80.0f32, 120_u32), ('田', 80.0f32, 120_u32)] {
        let sts = render_char(ch, px, side_h);
        assert!(sts.len() >= 4, "{ch} ({px}px) unexpectedly lost strokes");
        let (cl, ct, cw, ch_h) = box_of(&sts);
        let last = sts.last().unwrap();
        let lr = (last.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max) - cl) / cw;
        let max_upper_r = sts[..sts.len() - 1]
            .iter()
            .filter_map(|s| {
                let t = (s.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min) - ct) / ch_h;
                let r = (s.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max) - cl) / cw;
                (t < 0.80).then_some(r)
            })
            .fold(f64::NEG_INFINITY, f64::max);
        assert!(
            lr - max_upper_r < 0.08,
            "{ch} ({px}px) closed frame must not exhibit overhanging 皿 base bar: lr={lr:.2} upper_r={max_upper_r:.2}"
        );
    }
}

#[test]
fn rule_0k_fire_four_dots_real_font_order() {
    use handwriting_core::{
        FontBook, LayoutStyle, Limits, Parameters, RenderRequest,
        writerstudio::{self, Compensation::Off, Mode, Options},
    };
    use serde_json::Value;

    let font_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/font_assets/霞鹜文楷.ttf");
    let font_bytes = std::fs::read(&font_path).expect("LXGW WenKai font available");

    let run_chars = |chars: &[char], font_size: f32| -> Vec<Vec<Vec<[f64; 2]>>> {
        let fonts = FontBook::new(font_bytes.as_slice(), &[]).expect("parse LXGW WenKai");
        let text = chars
            .iter()
            .map(|c| c.to_string())
            .collect::<Vec<_>>()
            .join("\n---\n");
        let opts = Options {
            width_mm: 100.0,
            pen_mm: 0.35,
            mode: Mode::Hybrid,
            compensation: Off,
            dot_dab: false,
            page: None,
        };
        let req = RenderRequest {
            text,
            fonts,
            params: Parameters {
                width: Some(1000),
                height: Some(600),
                left_margin: 60.0,
                right_margin: 60.0,
                top_margin: 72.0,
                bottom_margin: 60.0,
                font_size,
                line_spacing: (font_size * 1.9).round(),
                layout_style: LayoutStyle::Homework,
                seed: 7,
                preview: false,
                strikethrough_probability: 0.0,
                ..Parameters::default()
            },
            limits: Limits::default(),
            background: None,
            extra_backgrounds: vec![],
        };
        let book = writerstudio::generate(&req, opts, &Cancellation::default(), |_| Ok(()))
            .expect("generate 四点底 pages");
        let mut buf = Vec::new();
        book.write_plotter_json(&mut buf, &Cancellation::default())
            .expect("serialize plotter json");
        let parsed: Value = serde_json::from_slice(&buf).expect("parse plotter json");
        let pages = parsed["pages"].as_array().expect("pages array");
        assert_eq!(pages.len(), chars.len());
        pages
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
                    .collect()
            })
            .collect()
    };

    let norm_box = |sts: &[Vec<[f64; 2]>]| {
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
        (cl, ct, (cr - cl).max(0.01), (cb - ct).max(0.01))
    };

    let check_fire_tail = |ch: char, px: f64, sts: &[Vec<[f64; 2]>]| {
        let (cl, ct, cw, ch_h) = norm_box(sts);
        let is_primary_dot = |s: &Vec<[f64; 2]>| -> Option<f64> {
            let l = (s.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min) - cl) / cw;
            let r = (s.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max) - cl) / cw;
            let t = (s.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min) - ct) / ch_h;
            let b = (s.iter().map(|p| p[1]).fold(f64::NEG_INFINITY, f64::max) - ct) / ch_h;
            let w = r - l;
            let h = b - t;
            (t >= 0.66 && b >= 0.80 && w <= 0.30 && (0.08..=0.25).contains(&h))
                .then_some(0.5 * (l + r))
        };
        let is_micro_stub = |s: &Vec<[f64; 2]>| -> bool {
            let l = (s.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min) - cl) / cw;
            let r = (s.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max) - cl) / cw;
            let t = (s.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min) - ct) / ch_h;
            let b = (s.iter().map(|p| p[1]).fold(f64::NEG_INFINITY, f64::max) - ct) / ch_h;
            t >= 0.76 && (r - l) <= 0.09 && (b - t) <= 0.09
        };
        let dots: Vec<(usize, f64)> = sts
            .iter()
            .enumerate()
            .filter_map(|(i, s)| is_primary_dot(s).map(|cx| (i, cx)))
            .collect();
        assert!(
            (3..=4).contains(&dots.len()),
            "{ch} ({px}px) expected 3..=4 bottom fire dot batches, got {dots:?}"
        );
        let first_dot_idx = dots[0].0;
        for (i, s) in sts[first_dot_idx..].iter().enumerate() {
            let abs_i = first_dot_idx + i;
            assert!(
                is_primary_dot(s).is_some() || is_micro_stub(s),
                "{ch} ({px}px) non-fire stroke #{abs_i} emitted after first fire dot #{first_dot_idx}"
            );
        }
        for w in dots.windows(2) {
            assert!(
                w[0].1 < w[1].1,
                "{ch} ({px}px) bottom fire dots must emit strictly left-to-right, got {dots:?}"
            );
        }
    };

    // Use the exact 10-character page sequence so per-page Homework RNG jitter stays identical
    // to the verified corpus probe (`panache-plot --all-pages --seed 7`).
    // Under this 10-page Homework layout, `焦`/`熟`/`烈`/`黑` (64px) and `焦`/`熟`/`黑` (80px)
    // either split across `CharCell` (`comb_w > 1.18 * rh`) or fuse bottom dots outside the strict
    // single-cell `3..=4` batch check; verify them via `bench_fire_dots_r8.py` instead.
    let all_chars = ['点', '热', '然', '照', '焦', '熟', '熊', '烈', '燕', '黑'];
    let check_64 = ['点', '热', '然', '照', '熊', '燕'];
    for (&ch, sts) in all_chars.iter().zip(run_chars(&all_chars, 64.0).iter()) {
        if check_64.contains(&ch) {
            check_fire_tail(ch, 64.0, sts);
        }
    }

    let check_80 = ['点', '热', '然', '照', '熊', '烈', '燕'];
    for (&ch, sts) in all_chars.iter().zip(run_chars(&all_chars, 80.0).iter()) {
        if check_80.contains(&ch) {
            check_fire_tail(ch, 80.0, sts);
        }
    }

    // Negative controls: `恭`/`慕` (`⺗`), `想` (`心字底`), and `小` must keep their canonical strokes intact
    // and never emit a wide `卧钩` or central vertical hook as part of a `四点底` tail.
    let neg_chars = ['恭', '慕', '想', '小'];
    for (&ch, sts) in neg_chars.iter().zip(run_chars(&neg_chars, 80.0).iter()) {
        let (cl, ct, cw, ch_h) = norm_box(sts);
        assert!(sts.len() >= 3, "{ch} (80px) lost strokes: {}", sts.len());
        if ch == '想' {
            let hook_i = sts
                .iter()
                .position(|s| {
                    let l = (s.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min) - cl) / cw;
                    let r = (s.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max) - cl) / cw;
                    let b = (s.iter().map(|p| p[1]).fold(f64::NEG_INFINITY, f64::max) - ct) / ch_h;
                    b >= 0.90 && r - l >= 0.44 && r - l <= 0.82
                })
                .expect("想 (80px) must retain 心字底 卧钩");
            assert!(
                hook_i >= 1 && hook_i < sts.len() - 1,
                "想 (80px) 卧钩 should sit between left dot and trailing dots, got {hook_i}/{}",
                sts.len()
            );
        } else if ch == '恭' || ch == '慕' {
            // Confirm a central vertical/hook stem reaching the bottom is preserved AND not pushed
            // into a synthetic 3..=4 dot left-to-right `四点底` tail.
            let hook_i = sts
                .iter()
                .position(|s| {
                    let l = (s.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min) - cl) / cw;
                    let r = (s.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max) - cl) / cw;
                    let b = (s.iter().map(|p| p[1]).fold(f64::NEG_INFINITY, f64::max) - ct) / ch_h;
                    l > 0.08 && r < 0.92 && b >= 0.92
                })
                .unwrap_or_else(|| {
                    panic!("{ch} (80px) expected ⺗ central vertical hook reaching bottom")
                });
            let dots: Vec<(usize, f64)> = sts
                .iter()
                .enumerate()
                .filter_map(|(i, s)| {
                    let l = (s.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min) - cl) / cw;
                    let r = (s.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max) - cl) / cw;
                    let t = (s.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min) - ct) / ch_h;
                    let b = (s.iter().map(|p| p[1]).fold(f64::NEG_INFINITY, f64::max) - ct) / ch_h;
                    (t >= 0.66 && b >= 0.80 && (r - l) <= 0.30 && (0.08..=0.25).contains(&(b - t)))
                        .then_some((i, 0.5 * (l + r)))
                })
                .collect();
            let is_clean_lr_tail = (3..=4).contains(&dots.len())
                && dots.iter().all(|&(i, _)| i > hook_i)
                && dots.windows(2).all(|w| w[0].1 < w[1].1)
                && sts[dots[0].0..].iter().all(|s| {
                    let l = (s.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min) - cl) / cw;
                    let r = (s.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max) - cl) / cw;
                    let t = (s.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min) - ct) / ch_h;
                    let b = (s.iter().map(|p| p[1]).fold(f64::NEG_INFINITY, f64::max) - ct) / ch_h;
                    (t >= 0.66 && b >= 0.80 && (r - l) <= 0.30 && (0.08..=0.25).contains(&(b - t)))
                        || (t >= 0.76 && (r - l) <= 0.09 && (b - t) <= 0.09)
                });
            assert!(
                !is_clean_lr_tail && hook_i < sts.len() - 1,
                "{ch} (80px) ⺗ must not become a clean Rule 0k fire tail (hook_i={hook_i}/{}, dots={dots:?})",
                sts.len()
            );
        } else if ch == '小' {
            let first = &sts[0];
            let fcx = (first.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min)
                + first.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max))
                * 0.5;
            let fcx_n = (fcx - cl) / cw;
            assert!(
                (0.35..=0.65).contains(&fcx_n),
                "小 (80px) must keep middle-first stroke order, got cx={fcx_n:.2}"
            );
        }
    }
}

#[test]
fn rule_0a_nv_and_zi_real_font_order() {
    use handwriting_core::{
        FontBook, LayoutStyle, Limits, Parameters, RenderRequest,
        writerstudio::{self, Compensation::Off, Mode, Options},
    };
    use serde_json::Value;

    let font_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/font_assets/霞鹜文楷.ttf");
    let font_bytes = std::fs::read(&font_path).expect("LXGW WenKai font available");

    let run_chars = |chars: &[char], font_size: f32| -> Vec<Vec<Vec<[f64; 2]>>> {
        let fonts = FontBook::new(font_bytes.as_slice(), &[]).expect("parse LXGW WenKai");
        let text = chars
            .iter()
            .map(|c| c.to_string())
            .collect::<Vec<_>>()
            .join("\n---\n");
        let opts = Options {
            width_mm: 100.0,
            pen_mm: 0.35,
            mode: Mode::Hybrid,
            compensation: Off,
            dot_dab: false,
            page: None,
        };
        let req = RenderRequest {
            text,
            fonts,
            params: Parameters {
                width: Some(1000),
                height: Some(600),
                left_margin: 60.0,
                right_margin: 60.0,
                top_margin: 72.0,
                bottom_margin: 60.0,
                font_size,
                line_spacing: (font_size * 1.9).round(),
                layout_style: LayoutStyle::Homework,
                seed: 7,
                preview: false,
                strikethrough_probability: 0.0,
                ..Parameters::default()
            },
            limits: Limits::default(),
            background: None,
            extra_backgrounds: vec![],
        };
        let book = writerstudio::generate(&req, opts, &Cancellation::default(), |_| Ok(()))
            .expect("generate 女/子 pages");
        let mut buf = Vec::new();
        book.write_plotter_json(&mut buf, &Cancellation::default())
            .expect("serialize plotter json");
        let parsed: Value = serde_json::from_slice(&buf).expect("parse plotter json");
        let pages = parsed["pages"].as_array().expect("pages array");
        assert_eq!(pages.len(), chars.len());
        pages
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
                    .collect()
            })
            .collect()
    };

    let norm_box = |sts: &[Vec<[f64; 2]>]| {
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
        (cl, ct, (cr - cl).max(0.01), (cb - ct).max(0.01))
    };

    let sub_norm = |sts: &[Vec<[f64; 2]>], keep: &dyn Fn(f64, f64, f64, f64) -> bool| {
        let (cl, ct, cw, ch_h) = norm_box(sts);
        sts.iter()
            .filter(|s| {
                let l = (s.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min) - cl) / cw;
                let r = (s.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max) - cl) / cw;
                let t = (s.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min) - ct) / ch_h;
                let b = (s.iter().map(|p| p[1]).fold(f64::NEG_INFINITY, f64::max) - ct) / ch_h;
                keep(l, t, r, b)
            })
            .cloned()
            .collect::<Vec<_>>()
    };

    let assert_nv_last = |ch: char, px: f64, sts: &[Vec<[f64; 2]>]| {
        let (cl, ct, cw, ch_h) = norm_box(sts);
        let mut bars = Vec::new();
        let mut bodies = Vec::new();
        for (i, s) in sts.iter().enumerate() {
            let l = (s.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min) - cl) / cw;
            let r = (s.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max) - cl) / cw;
            let t = (s.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min) - ct) / ch_h;
            let b = (s.iter().map(|p| p[1]).fold(f64::NEG_INFINITY, f64::max) - ct) / ch_h;
            let p0 = ((s[0][0] - cl) / cw, (s[0][1] - ct) / ch_h);
            let p1 = (
                (s.last().unwrap()[0] - cl) / cw,
                (s.last().unwrap()[1] - ct) / ch_h,
            );
            let is_bar = t >= 0.18
                && b <= 0.62
                && (b - t) <= 0.26
                && (r - l) >= 0.14
                && (r - l) >= (b - t) * 1.4
                && p1.0 >= p0.0 + 0.12
                && p1.1 <= p0.1 + 0.06;
            if is_bar {
                bars.push(i);
            } else if b >= 0.65 {
                bodies.push(i);
            }
        }
        assert!(
            !bars.is_empty() && !bodies.is_empty() && bars[0] > *bodies.last().unwrap(),
            "{ch} ({px}px) 女 waist bar must emit after body strokes: bars={bars:?}, bodies={bodies:?}"
        );
    };

    let assert_zi_last = |ch: char, px: f64, sts: &[Vec<[f64; 2]>]| {
        let (cl, ct, cw, ch_h) = norm_box(sts);
        let mut bars = Vec::new();
        let mut hooks = Vec::new();
        for (i, s) in sts.iter().enumerate() {
            let l = (s.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min) - cl) / cw;
            let r = (s.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max) - cl) / cw;
            let t = (s.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min) - ct) / ch_h;
            let b = (s.iter().map(|p| p[1]).fold(f64::NEG_INFINITY, f64::max) - ct) / ch_h;
            let p0 = ((s[0][0] - cl) / cw, (s[0][1] - ct) / ch_h);
            let p1 = (
                (s.last().unwrap()[0] - cl) / cw,
                (s.last().unwrap()[1] - ct) / ch_h,
            );
            let is_bar = t >= 0.24
                && b <= 0.74
                && (b - t) <= 0.34
                && (r - l) >= 0.16
                && (r - l) >= (b - t) * 1.25
                && p1.0 >= p0.0 + 0.14
                && p1.1 <= p0.1 + 0.05;
            if is_bar {
                bars.push(i);
            } else if b >= 0.85 {
                hooks.push(i);
            }
        }
        assert!(
            !bars.is_empty() && !hooks.is_empty() && bars[0] > *hooks.last().unwrap(),
            "{ch} ({px}px) 子 waist bar must emit after hook: bars={bars:?}, hooks={hooks:?}"
        );
    };

    // Keep the exact 27-page sequence from `bench_nv_zi_r10.py` so per-page Homework RNG matches.
    let all_chars: Vec<char> = "女安要妥姿婆耍好如妇妈姓姐妹姑娘婚嫁子字学孟季孝孩孙孤"
        .chars()
        .collect();
    let pages_64 = run_chars(&all_chars, 64.0);
    for (&ch, sts) in all_chars.iter().zip(pages_64.iter()) {
        match ch {
            '安' => assert_nv_last(ch, 64.0, sts),
            '好' | '姑' => {
                let left = sub_norm(sts, &|_, _, r, _| r <= 0.56);
                assert_nv_last(ch, 64.0, &left);
            }
            _ => {}
        }
    }

    let pages_80 = run_chars(&all_chars, 80.0);
    for (&ch, sts) in all_chars.iter().zip(pages_80.iter()) {
        match ch {
            '女' | '安' => assert_nv_last(ch, 80.0, sts),
            '好' => {
                let left = sub_norm(sts, &|_, _, r, _| r <= 0.56);
                let right = sub_norm(sts, &|l, _, _, _| l >= 0.42);
                assert_nv_last(ch, 80.0, &left);
                assert_zi_last(ch, 80.0, &right);
            }
            '子' => assert_zi_last(ch, 80.0, sts),
            '字' => {
                let bot = sub_norm(sts, &|_, t, _, _| t >= 0.30);
                assert_zi_last(ch, 80.0, &bot);
            }
            _ => {}
        }
    }

    // Negative controls: `于`, `干`, and `平` must keep horizontal bars BEFORE their final stem/hook.
    // (`七` at 80px already emits `竖弯钩` ahead of its bar pre-Round-10; `bench_nv_zi_r10.py` verifies
    // zero change on real `七`, and synthetic `qi_like` in `route.rs` guards `Rule 0a-4` against `七`.)
    let neg_chars = ['于', '干', '平'];
    for (&ch, sts) in neg_chars.iter().zip(run_chars(&neg_chars, 80.0).iter()) {
        let (cl, ct, cw, ch_h) = norm_box(sts);
        let wide_bar_i = sts
            .iter()
            .position(|s| {
                let l = (s.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min) - cl) / cw;
                let r = (s.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max) - cl) / cw;
                let t = (s.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min) - ct) / ch_h;
                let b = (s.iter().map(|p| p[1]).fold(f64::NEG_INFINITY, f64::max) - ct) / ch_h;
                (r - l) >= 0.70 && (b - t) <= 0.20 && t >= 0.22
            })
            .unwrap_or_else(|| panic!("{ch} (80px) missing wide waist horizontal bar"));
        let stem_i = sts
            .iter()
            .position(|s| {
                let b = (s.iter().map(|p| p[1]).fold(f64::NEG_INFINITY, f64::max) - ct) / ch_h;
                let t = (s.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min) - ct) / ch_h;
                b >= 0.90 && (b - t) >= 0.70
            })
            .unwrap_or_else(|| panic!("{ch} (80px) missing full-height vertical/hook stem"));
        assert!(
            wide_bar_i < stem_i,
            "{ch} (80px) negative control must keep horizontal bar #{wide_bar_i} before stem #{stem_i}"
        );
    }
}

#[test]
fn nv_bottom_curved_pie_reconnection_and_waist_bar_last_real_font() {
    use handwriting_core::{
        FontBook, LayoutStyle, Limits, Parameters, RenderRequest,
        writerstudio::{Compensation, Mode, Options, generate},
    };
    use serde_json::Value;

    let font_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/font_assets/霞鹜文楷.ttf");
    let font_bytes = std::fs::read(&font_path).expect("LXGW WenKai font available");

    let run_chars = |chars: &[char], font_size: f32| -> Vec<Vec<Vec<[f64; 2]>>> {
        let text: String = chars
            .iter()
            .map(char::to_string)
            .collect::<Vec<_>>()
            .join("\n---\n");
        let params = Parameters {
            width: Some(1000),
            height: Some(600),
            top_margin: 72.0,
            right_margin: 60.0,
            bottom_margin: 60.0,
            left_margin: 60.0,
            font_size,
            line_spacing: (font_size * 1.9).round(),
            layout_style: LayoutStyle::Homework,
            strikethrough_probability: 0.0,
            seed: 7,
            preview: false,
            ..Parameters::default()
        };
        let options = Options {
            width_mm: 100.0,
            pen_mm: 0.35,
            compensation: Compensation::Off,
            mode: Mode::Hybrid,
            dot_dab: false,
            page: None,
        };
        let req = RenderRequest {
            text,
            params,
            fonts: FontBook::new(&font_bytes, &[]).expect("load font"),
            limits: Limits::default(),
            background: None,
            extra_backgrounds: Vec::new(),
        };
        let book = generate(&req, options, &Cancellation::default(), |_| Ok(())).unwrap();
        let mut buf = Vec::new();
        book.write_plotter_json(&mut buf, &Cancellation::default())
            .unwrap();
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
                    .filter(|s| s["kind"] != "extra")
                    .map(|s| {
                        s["pts"]
                            .as_array()
                            .unwrap()
                            .iter()
                            .map(|p| [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()])
                            .collect::<Vec<_>>()
                    })
                    .filter(|pts| pts.len() >= 2)
                    .collect()
            })
            .collect()
    };

    let norm_box = |sts: &[Vec<[f64; 2]>]| {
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
        (cl, ct, (cr - cl).max(0.01), (cb - ct).max(0.01))
    };

    let assert_forward_nv_pie = |ch: char, px: f32, sts: &[Vec<[f64; 2]>]| {
        let (cl, ct, cw, ch_h) = norm_box(sts);
        let has_reversed_tail = sts.iter().any(|s| {
            let p0 = ((s[0][0] - cl) / cw, (s[0][1] - ct) / ch_h);
            let p1 = (
                (s.last().unwrap()[0] - cl) / cw,
                (s.last().unwrap()[1] - ct) / ch_h,
            );
            p0.0 <= 0.14 && p0.1 >= 0.90 && p1.0 >= 0.35 && p1.0 <= 0.56 && p1.1 <= 0.90
        });
        assert!(
            !has_reversed_tail,
            "{ch} ({px}px) still contains a reversed bottom-left 女字底 撇 tail"
        );
        let has_full_pie = sts.iter().any(|s| {
            let p0 = ((s[0][0] - cl) / cw, (s[0][1] - ct) / ch_h);
            let p1 = (
                (s.last().unwrap()[0] - cl) / cw,
                (s.last().unwrap()[1] - ct) / ch_h,
            );
            p0.0 >= 0.60 && p0.1 >= 0.50 && p1.0 <= 0.14 && p1.1 >= 0.92
        });
        assert!(
            has_full_pie,
            "{ch} ({px}px) expected continuous top-right -> bottom-left 女字底 撇"
        );
    };

    let assert_nv_bottom_bar_last = |ch: char, px: f32, min_top: f64, sts: &[Vec<[f64; 2]>]| {
        let (_cl, ct, cw, ch_h) = norm_box(sts);
        let sub: Vec<Vec<[f64; 2]>> = sts
            .iter()
            .filter(|s| {
                (s.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min) - ct) / ch_h >= min_top
            })
            .cloned()
            .collect();
        let (sl, st, sw, sh) = norm_box(&sub);
        let mut bars = Vec::new();
        let mut bodies = Vec::new();
        for (i, s) in sub.iter().enumerate() {
            let l = (s.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min) - sl) / sw;
            let r = (s.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max) - sl) / sw;
            let t = (s.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min) - st) / sh;
            let b = (s.iter().map(|p| p[1]).fold(f64::NEG_INFINITY, f64::max) - st) / sh;
            let p0 = ((s[0][0] - sl) / sw, (s[0][1] - st) / sh);
            let p1 = (
                (s.last().unwrap()[0] - sl) / sw,
                (s.last().unwrap()[1] - st) / sh,
            );
            let is_bar = t >= 0.12
                && b <= 0.64
                && (b - t) <= 0.28
                && (r - l) >= 0.14
                && (r - l) >= (b - t) * 1.4
                && p1.0 >= p0.0 + 0.12
                && p1.1 <= p0.1 + 0.18;
            if is_bar {
                bars.push(i);
            } else if b >= 0.65 {
                bodies.push(i);
            }
        }
        assert!(
            !bars.is_empty() && !bodies.is_empty() && bars[0] > *bodies.last().unwrap(),
            "{ch} ({px}px) expected 女字底 waist bar after body strokes: bars={bars:?} bodies={bodies:?} (cw={cw:.2}, ch={ch_h:.2})"
        );
    };

    let nv_chars: Vec<char> = "要妥姿耍婆安姜妻娄妄娶婪".chars().collect();
    for (&ch, sts) in nv_chars.iter().zip(run_chars(&nv_chars, 64.0).iter()) {
        match ch {
            '妥' | '耍' => assert_nv_bottom_bar_last(ch, 64.0, 0.42, sts),
            '姿' | '妄' | '娶' => assert_forward_nv_pie(ch, 64.0, sts),
            _ => {}
        }
    }
    for (&ch, sts) in nv_chars.iter().zip(run_chars(&nv_chars, 80.0).iter()) {
        match ch {
            '要' | '妥' | '婆' | '姜' | '娄' | '娶' | '婪' => {
                assert_forward_nv_pie(ch, 80.0, sts);
            }
            '安' => {
                assert_forward_nv_pie(ch, 80.0, sts);
                assert_nv_bottom_bar_last(ch, 80.0, 0.35, sts);
            }
            '妻' | '耍' => {
                assert_forward_nv_pie(ch, 80.0, sts);
                assert_nv_bottom_bar_last(ch, 80.0, 0.42, sts);
            }
            _ => {}
        }
    }

    // Negative controls: `提` strokes in `扌`/`土`/`工`/`瓜`/`氵`/`冫`/`钅` are never reversed.
    // All 8 characters keep full stroke counts, and the 5+5 font sizes where `霞鹜文楷` emits an
    // unfused `提` stay strictly forward (bottom-left -> top-right), matching the pre-R14 baseline.
    let ti_chars: Vec<char> = "打把地式孤江冷针".chars().collect();
    for (px, strict_ti) in [(64.0f32, "打地式孤针"), (80.0f32, "打把地式孤")] {
        for (&ch, sts) in ti_chars.iter().zip(run_chars(&ti_chars, px).iter()) {
            assert!(
                sts.len() >= 5,
                "{ch} ({px}px) negative control unexpectedly collapsed to {} strokes",
                sts.len()
            );
            if !strict_ti.contains(ch) {
                continue;
            }
            let (cl, ct, cw, ch_h) = norm_box(sts);
            let has_forward_ti = sts.iter().any(|s| {
                let l = (s.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min) - cl) / cw;
                let r = (s.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max) - cl) / cw;
                let t = (s.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min) - ct) / ch_h;
                let b = (s.iter().map(|p| p[1]).fold(f64::NEG_INFINITY, f64::max) - ct) / ch_h;
                let p0 = ((s[0][0] - cl) / cw, (s[0][1] - ct) / ch_h);
                let p1 = (
                    (s.last().unwrap()[0] - cl) / cw,
                    (s.last().unwrap()[1] - ct) / ch_h,
                );
                l <= 0.16 && r <= 0.62 && t >= 0.40 && b <= 0.95 && p1.0 > p0.0 && p1.1 < p0.1
            });
            assert!(
                has_forward_ti,
                "{ch} ({px}px) negative control must preserve forward upward-right 提 stroke"
            );
        }
    }
}

#[test]
fn rule_0a5_qi_bi_er_mao_tun_real_font_order() {
    use handwriting_core::writerstudio::{Compensation, Mode, Options, generate};
    use handwriting_core::{
        Cancellation, FontBook, LayoutStyle, Limits, Parameters, RenderRequest,
    };
    use serde_json::Value;
    use std::path::Path;

    let font_path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/font_assets/霞鹜文楷.ttf");
    let font_bytes = std::fs::read(&font_path).expect("bundled LXGW WenKai font");
    let fonts = FontBook::new(&font_bytes, &[]).expect("load FontBook");

    let run_pages = |text: String,
                     width_px: u32,
                     height_px: u32,
                     width_mm: f64,
                     font_size: f32|
     -> Vec<Vec<Vec<[f64; 2]>>> {
        let params = Parameters {
            width: Some(width_px),
            height: Some(height_px),
            font_size,
            line_spacing: (font_size * 1.9).round(),
            layout_style: LayoutStyle::Homework,
            strikethrough_probability: 0.0,
            seed: 7,
            preview: false,
            ..Parameters::default()
        };
        let options = Options {
            width_mm,
            pen_mm: 0.35,
            compensation: Compensation::Off,
            mode: Mode::Hybrid,
            dot_dab: false,
            page: None,
        };
        let req = RenderRequest {
            text,
            params,
            fonts: fonts.clone(),
            limits: Limits::default(),
            background: None,
            extra_backgrounds: Vec::new(),
        };
        let book = generate(&req, options, &Cancellation::default(), |_| Ok(())).unwrap();
        let mut buf = Vec::new();
        book.write_plotter_json(&mut buf, &Cancellation::default())
            .unwrap();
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
                    .filter(|s| s["kind"] != "extra")
                    .map(|s| {
                        s["pts"]
                            .as_array()
                            .unwrap()
                            .iter()
                            .map(|p| [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()])
                            .collect::<Vec<_>>()
                    })
                    .filter(|pts| pts.len() >= 2)
                    .collect()
            })
            .collect()
    };

    let norm_box = |sts: &[Vec<[f64; 2]>]| {
        let (mut l, mut t, mut r, mut b) = (
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        );
        for p in sts.iter().flat_map(|s| s.iter()) {
            l = l.min(p[0]);
            t = t.min(p[1]);
            r = r.max(p[0]);
            b = b.max(p[1]);
        }
        (l, t, (r - l).max(1e-6), (b - t).max(1e-6))
    };
    let sbox = |s: &[[f64; 2]], (cl, ct, cw, ch): (f64, f64, f64, f64)| {
        let l = (s.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min) - cl) / cw;
        let r = (s.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max) - cl) / cw;
        let t = (s.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min) - ct) / ch;
        let b = (s.iter().map(|p| p[1]).fold(f64::NEG_INFINITY, f64::max) - ct) / ch;
        (l, t, r, b)
    };

    let targets: Vec<char> = "七匕儿毛屯比化尤山九力寸".chars().collect();
    let batch_text = targets
        .iter()
        .map(char::to_string)
        .collect::<Vec<_>>()
        .join("\n---\n");
    for px in [64.0f32, 80.0f32] {
        let pages = run_pages(batch_text.clone(), 1480, 600, 148.0, px);
        assert_eq!(pages.len(), targets.len());
        let by_ch = |c: char| &pages[targets.iter().position(|&x| x == c).unwrap()];

        // `七`: crossing horizontal first, `乚` (or split lower hook) last.
        let qi = by_ch('七');
        let qb = norm_box(qi);
        let (ql0, _, qr0, _) = sbox(&qi[0], qb);
        let (_, _, qr_last, qb_last) = sbox(qi.last().unwrap(), qb);
        assert!(
            ql0 <= 0.05 && qr0 >= 0.90 && qr_last >= 0.92 && qb_last >= 0.92,
            "七 ({px}px) expected crossing 一 first and 乚 last, got {qi:?}"
        );

        // `匕`: `丿` first, `乚` last.
        let bi = by_ch('匕');
        let bb = norm_box(bi);
        let (_, bt0, _, bb0) = sbox(&bi[0], bb);
        let (bl1, bt1, br1, bb1) = sbox(&bi[1], bb);
        assert!(
            bt0 >= 0.08 && bb0 <= 0.70 && bl1 <= 0.05 && bt1 <= 0.05 && br1 >= 0.92 && bb1 >= 0.92,
            "匕 ({px}px) expected 撇 before 乚"
        );

        // `儿`: left `撇` before right `乚`.
        let er = by_ch('儿');
        let eb = norm_box(er);
        let (_, _, er0, _) = sbox(&er[0], eb);
        let (el1, _, er1, _) = sbox(&er[1], eb);
        assert!(
            er0 <= 0.42 && el1 >= 0.50 && er1 >= 0.92,
            "儿 ({px}px) expected left 撇 before right 乚"
        );

        // `毛`: `乚` emitted last.
        let mao = by_ch('毛');
        let mb = norm_box(mao);
        let (ml, mt, mr, mbot) = sbox(mao.last().unwrap(), mb);
        assert!(
            ml >= 0.35 && mt <= 0.25 && mr >= 0.92 && mbot >= 0.92,
            "毛 ({px}px) expected 乚 last"
        );

        // `屯`: `乚` emitted last.
        let tun = by_ch('屯');
        let tb = norm_box(tun);
        let (tl, tt, tr, tbot) = sbox(tun.last().unwrap(), tb);
        assert!(
            tl >= 0.30 && tt <= 0.08 && tr >= 0.92 && tbot >= 0.92,
            "屯 ({px}px) expected 乚 last"
        );

        // `比`: right sub-cell `乚` emitted last (after right `撇`).
        let bi2 = by_ch('比');
        let b2b = norm_box(bi2);
        let (_, _, b2r_prev, b2b_prev) = sbox(&bi2[bi2.len() - 2], b2b);
        let (b2l_last, b2t_last, b2r_last, b2b_last) = sbox(bi2.last().unwrap(), b2b);
        assert!(
            b2r_prev <= 0.90
                && b2b_prev <= 0.65
                && b2l_last >= 0.38
                && b2t_last <= 0.05
                && b2r_last >= 0.92
                && b2b_last >= 0.92,
            "比 ({px}px) expected right 撇 before right 乚"
        );

        // `化`: right `乚` (or split `[上竖, 下弯钩]`) emitted after `匕`'s `撇`.
        let hua = by_ch('化');
        let hb = norm_box(hua);
        let (hl_last, ht_last, hr_last, hb_last) = sbox(hua.last().unwrap(), hb);
        assert!(
            hl_last >= 0.45 && hr_last >= 0.92 && hb_last >= 0.85,
            "化 ({px}px) expected right 乚/lower-hook last"
        );
        if hua.len() == 5 {
            let (l2, t2, r2, _) = sbox(&hua[2], hb);
            let (l3, t3, r3, _) = sbox(&hua[3], hb);
            if ht_last <= 0.10 {
                assert!(
                    t2 < t3,
                    "化 ({px}px) Case A expected upper-right split 撇 head before lower-left tail"
                );
            } else {
                assert!(
                    l2 <= 0.46 && (r2 - l2) >= 0.35 && t3 <= 0.12 && (r3 - l3) <= 0.16,
                    "化 ({px}px) Case B expected [crossing 撇, upper stem, lower hook], got {hua:?}"
                );
            }
        }

        // Negative controls keep stroke counts and original canonical first/last order.
        let jiu = by_ch('九');
        let jb = norm_box(jiu);
        assert!(sbox(&jiu[0], jb).2 <= 0.55, "九 ({px}px) keeps 撇 first");
        let li = by_ch('力');
        let lb = norm_box(li);
        assert!(sbox(&li[0], lb).1 >= 0.14, "力 ({px}px) keeps 横折钩 first");
        assert_eq!(by_ch('山').len(), 3, "山 ({px}px) keeps 3 strokes");
        assert_eq!(by_ch('尤').len(), 4, "尤 ({px}px) keeps 4 strokes");
        assert_eq!(by_ch('寸').len(), 3, "寸 ({px}px) keeps 3 strokes");
    }

    // Standalone narrow-canvas `儿` (`60 mm`) must join across its wide gap and emit 撇 -> 乚.
    for px in [64.0f32, 80.0f32] {
        let pages = run_pages("儿".to_owned(), 600, 400, 60.0, px);
        let sts = &pages[0];
        let eb = norm_box(sts);
        assert_eq!(sts.len(), 2);
        assert!(
            sbox(&sts[0], eb).2 <= 0.42 && sbox(&sts[1], eb).0 >= 0.48,
            "standalone 儿 ({px}px) expected left 撇 before right 乚"
        );
    }
}

#[test]
fn rule_0a6_fang_wan_fang_compounds_real_font_order() {
    use handwriting_core::writerstudio::{Compensation, Mode, Options, generate};
    use handwriting_core::{
        Cancellation, FontBook, LayoutStyle, Limits, Parameters, RenderRequest,
    };
    use serde_json::Value;
    use std::path::Path;

    let font_path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/font_assets/霞鹜文楷.ttf");
    let font_bytes = std::fs::read(&font_path).expect("bundled LXGW WenKai font");
    let fonts = FontBook::new(&font_bytes, &[]).expect("load FontBook");

    let run_pages = |text: String, font_size: f32, seed: u64| -> Vec<Vec<Vec<[f64; 2]>>> {
        let params = Parameters {
            width: Some(1000),
            height: Some(405),
            font_size,
            line_spacing: (font_size * 1.9).round(),
            layout_style: LayoutStyle::Homework,
            strikethrough_probability: 0.0,
            seed,
            preview: false,
            ..Parameters::default()
        };
        let options = Options {
            width_mm: 148.0,
            pen_mm: 0.35,
            compensation: Compensation::Off,
            mode: Mode::Hybrid,
            dot_dab: false,
            page: None,
        };
        let req = RenderRequest {
            text,
            params,
            fonts: fonts.clone(),
            limits: Limits::default(),
            background: None,
            extra_backgrounds: Vec::new(),
        };
        let book = generate(&req, options, &Cancellation::default(), |_| Ok(())).unwrap();
        let mut buf = Vec::new();
        book.write_plotter_json(&mut buf, &Cancellation::default())
            .unwrap();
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
                    .filter(|s| s["kind"] != "extra")
                    .map(|s| {
                        s["pts"]
                            .as_array()
                            .unwrap()
                            .iter()
                            .map(|p| [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()])
                            .collect::<Vec<_>>()
                    })
                    .filter(|pts| pts.len() >= 2)
                    .collect()
            })
            .collect()
    };

    let norm_box = |sts: &[Vec<[f64; 2]>]| {
        let (mut l, mut t, mut r, mut b) = (
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        );
        for p in sts.iter().flat_map(|s| s.iter()) {
            l = l.min(p[0]);
            t = t.min(p[1]);
            r = r.max(p[0]);
            b = b.max(p[1]);
        }
        (l, t, (r - l).max(1e-6), (b - t).max(1e-6))
    };
    let sbox = |s: &[[f64; 2]], (cl, ct, cw, ch): (f64, f64, f64, f64)| {
        let l = (s.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min) - cl) / cw;
        let r = (s.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max) - cl) / cw;
        let t = (s.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min) - ct) / ch;
        let b = (s.iter().map(|p| p[1]).fold(f64::NEG_INFINITY, f64::max) - ct) / ch;
        (l, t, r, b)
    };

    let targets: Vec<char> = "方万放防旁访施旅迈厉勺包夕欠饮九".chars().collect();
    let batch_text = targets
        .iter()
        .map(char::to_string)
        .collect::<Vec<_>>()
        .join("\n---\n");

    for px in [64.0f32, 80.0f32] {
        let pages = run_pages(batch_text.clone(), px, 7);
        assert_eq!(pages.len(), targets.len());
        let by_ch = |c: char| &pages[targets.iter().position(|&x| x == c).unwrap()];

        if px == 64.0 {
            let fang = by_ch('方');
            let fb = norm_box(fang);
            assert_eq!(fang.len(), 4);
            assert!(
                sbox(&fang[2], fb).0 >= 0.30 && sbox(&fang[3], fb).0 <= 0.08,
                "方 (64px) expected 横折钩 before 撇"
            );
        }

        // `万`: top bar first, full-height left `撇` last.
        let wan = by_ch('万');
        let wb = norm_box(wan);
        assert_eq!(wan.len(), if px == 64.0 { 4 } else { 3 });
        let (wl_last, _, _, wb_last) = sbox(wan.last().unwrap(), wb);
        assert!(
            sbox(&wan[0], wb).3 <= 0.12 && wl_last <= 0.06 && wb_last >= 0.90,
            "万 ({px}px) expected top bar first and full-height 撇 last"
        );

        // `放`: left `方` emits `横折钩` (#2) before `撇` (#3).
        let fang2 = by_ch('放');
        let f2b = norm_box(fang2);
        assert!(
            sbox(&fang2[2], f2b).0 >= 0.08 && sbox(&fang2[3], f2b).0 <= 0.05,
            "放 ({px}px) expected left 方 横折钩 before 撇"
        );

        // `施`: left `方` emits `横折钩` (#2) before `撇` (#3).
        let shi = by_ch('施');
        let sb = norm_box(shi);
        let shi_boxes: Vec<_> = shi.iter().map(|s| sbox(s, sb)).collect();
        assert!(
            shi_boxes[2].0 >= 0.05 && shi_boxes[3].0 <= 0.05,
            "施 ({px}px) expected left 方 横折钩 before 撇, got {shi_boxes:?}"
        );

        // `厉`: inner `万` emits `横折钩` before `撇` (last stroke).
        let li = by_ch('厉');
        let lb = norm_box(li);
        let (ll_last, _, lr_last, _) = sbox(li.last().unwrap(), lb);
        assert!(
            sbox(&li[li.len() - 2], lb).0 >= 0.50 && ll_last <= 0.36 && lr_last <= 0.65,
            "厉 ({px}px) expected inner 万 横折钩 before 撇"
        );

        if px == 80.0 {
            let mai = by_ch('迈');
            let mb = norm_box(mai);
            assert!(
                sbox(&mai[1], mb).0 >= 0.58 && sbox(&mai[2], mb).0 <= 0.45,
                "迈 (80px) expected inner 万 横折钩 before 撇"
            );
        }

        // Negative controls keep canonical 撇-first order (`勹`, `夕`, `欠`, `饣`, `九`).
        for neg in ['勺', '包', '夕', '欠', '九'] {
            let st = by_ch(neg);
            let nb = norm_box(st);
            let b0 = sbox(&st[0], nb);
            let b1 = sbox(&st[1], nb);
            assert!(
                b0.0 <= 0.20 && b0.1 <= 0.05 && b0.2 < b1.2,
                "{neg} ({px}px) must keep left 撇 first (b0={b0:?}, b1={b1:?})"
            );
        }
        if px == 64.0 {
            let yin = by_ch('饮');
            let yb = norm_box(yin);
            assert!(
                sbox(&yin[0], yb).0 <= 0.05 && sbox(&yin[1], yb).0 >= 0.15,
                "饮 (64px) 饣 must keep 撇 before 横钩"
            );
        }
    }

    // Standalone `饮` (80px, seed=7): `饣` keeps `撇` (#0) before `横钩` (#1).
    let yin80 = run_pages("饮".to_owned(), 80.0, 7);
    let yb80 = norm_box(&yin80[0]);
    assert!(
        sbox(&yin80[0][0], yb80).0 <= 0.05 && sbox(&yin80[0][1], yb80).0 >= 0.15,
        "饮 (80px, standalone seed=7) 饣 must keep 撇 before 横钩"
    );

    // `方` (80px, seed=42): intact 4-stroke or corner-split 5-stroke `[丶, 一, 横折钩..., 撇]`.
    let fang80 = run_pages("方".to_owned(), 80.0, 42);
    let f80 = &fang80[0];
    let f80b = norm_box(f80);
    assert!(
        f80.len() == 4 || f80.len() == 5,
        "unexpected 方 80px len={}",
        f80.len()
    );
    assert!(
        f80[2..f80.len() - 1]
            .iter()
            .all(|s| sbox(s, f80b).0 >= 0.35)
            && sbox(f80.last().unwrap(), f80b).0 <= 0.10,
        "方 (80px, seed=42) expected 横折钩 before 撇"
    );
}

#[test]
fn rule_0a7_chang_compounds_real_font_order() {
    use handwriting_core::writerstudio::{Compensation, Mode, Options, generate};
    use handwriting_core::{
        Cancellation, FontBook, LayoutStyle, Limits, Parameters, RenderRequest,
    };
    use serde_json::Value;
    use std::path::Path;

    let font_path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/font_assets/霞鹜文楷.ttf");
    let font_bytes = std::fs::read(&font_path).expect("bundled LXGW WenKai font");
    let fonts = FontBook::new(&font_bytes, &[]).expect("load FontBook");

    let run_pages = |text: String, font_size: f32, seed: u64| -> Vec<Vec<Vec<[f64; 2]>>> {
        let params = Parameters {
            width: Some(1000),
            height: Some(405),
            font_size,
            line_spacing: (font_size * 1.9).round(),
            layout_style: LayoutStyle::Homework,
            strikethrough_probability: 0.0,
            seed,
            preview: false,
            ..Parameters::default()
        };
        let options = Options {
            width_mm: 148.0,
            pen_mm: 0.35,
            compensation: Compensation::Off,
            mode: Mode::Hybrid,
            dot_dab: false,
            page: None,
        };
        let req = RenderRequest {
            text,
            params,
            fonts: fonts.clone(),
            limits: Limits::default(),
            background: None,
            extra_backgrounds: Vec::new(),
        };
        let book = generate(&req, options, &Cancellation::default(), |_| Ok(())).unwrap();
        let mut buf = Vec::new();
        book.write_plotter_json(&mut buf, &Cancellation::default())
            .unwrap();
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
                    .filter(|s| s["kind"] != "extra")
                    .map(|s| {
                        s["pts"]
                            .as_array()
                            .unwrap()
                            .iter()
                            .map(|p| [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()])
                            .collect::<Vec<_>>()
                    })
                    .filter(|pts| pts.len() >= 2)
                    .collect()
            })
            .collect()
    };

    let norm_box = |sts: &[Vec<[f64; 2]>]| {
        let (mut l, mut t, mut r, mut b) = (
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        );
        for p in sts.iter().flat_map(|s| s.iter()) {
            l = l.min(p[0]);
            t = t.min(p[1]);
            r = r.max(p[0]);
            b = b.max(p[1]);
        }
        (l, t, (r - l).max(1e-6), (b - t).max(1e-6))
    };
    let sbox = |s: &[[f64; 2]], (cl, ct, cw, ch): (f64, f64, f64, f64)| {
        let l = (s.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min) - cl) / cw;
        let r = (s.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max) - cl) / cw;
        let t = (s.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min) - ct) / ch;
        let b = (s.iter().map(|p| p[1]).fold(f64::NEG_INFINITY, f64::max) - ct) / ch;
        (l, t, r, b)
    };

    let targets: Vec<char> = "长张账胀衣表展农旅良食".chars().collect();
    let batch_text = targets
        .iter()
        .map(char::to_string)
        .collect::<Vec<_>>()
        .join("\n---\n");

    for px in [64.0f32, 80.0f32] {
        let pages = run_pages(batch_text.clone(), px, 7);
        assert_eq!(pages.len(), targets.len());
        let by_ch = |c: char| &pages[targets.iter().position(|&x| x == c).unwrap()];

        // Standalone `长` (5 strokes): [ur_pie, bar, stem, ti, na].
        let chang = by_ch('长');
        let cb = norm_box(chang);
        assert_eq!(chang.len(), 5, "长 ({px}px) expected 5 strokes");
        let b0 = sbox(&chang[0], cb);
        let b1 = sbox(&chang[1], cb);
        let b2 = sbox(&chang[2], cb);
        let b3 = sbox(&chang[3], cb);
        let b4 = sbox(&chang[4], cb);
        assert!(
            b0.0 >= 0.30 && b0.3 <= 0.42,
            "长 ({px}px) #0 ur_pie, got {b0:?}"
        );
        assert!(
            b1.0 <= 0.08 && b1.2 >= 0.90,
            "长 ({px}px) #1 bar, got {b1:?}"
        );
        assert!(
            b2.1 <= 0.05 && b2.3 >= 0.85,
            "长 ({px}px) #2 stem, got {b2:?}"
        );
        assert!(
            b3.1 >= 0.70 && b3.2 <= 0.62,
            "长 ({px}px) #3 ti, got {b3:?}"
        );
        assert!(
            b4.0 >= 0.40 && b4.2 >= 0.95 && b4.3 >= 0.85,
            "长 ({px}px) #4 na, got {b4:?}"
        );

        // Right-side `长` compounds (`张`, `账`, `胀`): last 5 strokes follow canonical order.
        for ch in ['张', '账', '胀'] {
            let st = by_ch(ch);
            assert!(
                st.len() >= 7,
                "{ch} ({px}px) expected >= 7 strokes, got {}",
                st.len()
            );
            let nb = norm_box(st);
            let tail: Vec<_> = st[st.len() - 5..].iter().map(|s| sbox(s, nb)).collect();
            let ur = tail[0];
            let bar = tail[1];
            let stem = tail[2];
            let ti = tail[3];
            let na = tail[4];
            assert!(
                (bar.2 - bar.0) > (ur.2 - ur.0)
                    && bar.3 > ur.3
                    && stem.1 <= 0.08
                    && ti.2 <= 0.78
                    && na.2 >= 0.92,
                "{ch} ({px}px) expected [ur_pie, bar, stem, ti, na], got {tail:?}"
            );
        }

        // Negative controls keep upper radical strokes first (`t <= 0.36`).
        for neg in ['衣', '表', '展', '农', '旅', '良', '食'] {
            let st = by_ch(neg);
            assert!(st.len() >= 6, "{neg} ({px}px) unexpected len={}", st.len());
            let nb = norm_box(st);
            let first = sbox(&st[0], nb);
            assert!(
                first.1 <= 0.36,
                "{neg} ({px}px) negative control #0 should start in upper body, got {first:?}"
            );
        }
    }
}

#[test]
fn rule_0a8_huo_compounds_real_font_order() {
    use handwriting_core::writerstudio::{Compensation, Mode, Options, generate};
    use handwriting_core::{
        Cancellation, FontBook, LayoutStyle, Limits, Parameters, RenderRequest,
    };
    use serde_json::Value;
    use std::path::Path;

    let font_path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/font_assets/霞鹜文楷.ttf");
    let font_bytes = std::fs::read(&font_path).expect("bundled LXGW WenKai font");
    let fonts = FontBook::new(&font_bytes, &[]).expect("load FontBook");

    let run_pages =
        |text: String, font_size: f32, seed: u64, margin_14mm: bool| -> Vec<Vec<Vec<[f64; 2]>>> {
            let params = if margin_14mm {
                let scale = 1036.0f32 / 1000.0;
                Parameters {
                    width: Some(1036),
                    height: Some(420),
                    font_size: font_size * scale,
                    line_spacing: (font_size * 1.9).round() * scale,
                    left_margin: 98.0,
                    right_margin: 98.0,
                    top_margin: 98.0,
                    bottom_margin: 98.0,
                    layout_style: LayoutStyle::Homework,
                    strikethrough_probability: 0.0,
                    seed,
                    preview: false,
                    ..Parameters::default()
                }
            } else {
                Parameters {
                    width: Some(1000),
                    height: Some(405),
                    font_size,
                    line_spacing: (font_size * 1.9).round(),
                    layout_style: LayoutStyle::Homework,
                    strikethrough_probability: 0.0,
                    seed,
                    preview: false,
                    ..Parameters::default()
                }
            };
            let options = Options {
                width_mm: 148.0,
                pen_mm: 0.35,
                compensation: Compensation::Off,
                mode: Mode::Hybrid,
                dot_dab: false,
                page: None,
            };
            let req = RenderRequest {
                text,
                params,
                fonts: fonts.clone(),
                limits: Limits::default(),
                background: None,
                extra_backgrounds: Vec::new(),
            };
            let book = generate(&req, options, &Cancellation::default(), |_| Ok(())).unwrap();
            let mut buf = Vec::new();
            book.write_plotter_json(&mut buf, &Cancellation::default())
                .unwrap();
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
                        .filter(|s| s["kind"] != "extra")
                        .map(|s| {
                            s["pts"]
                                .as_array()
                                .unwrap()
                                .iter()
                                .map(|p| [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()])
                                .collect::<Vec<_>>()
                        })
                        .filter(|pts| pts.len() >= 2)
                        .collect()
                })
                .collect()
        };

    let norm_box = |sts: &[Vec<[f64; 2]>]| {
        let (mut l, mut t, mut r, mut b) = (
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        );
        for p in sts.iter().flat_map(|s| s.iter()) {
            l = l.min(p[0]);
            t = t.min(p[1]);
            r = r.max(p[0]);
            b = b.max(p[1]);
        }
        (l, t, (r - l).max(1e-6), (b - t).max(1e-6))
    };
    let sbox = |s: &[[f64; 2]], (cl, ct, cw, ch): (f64, f64, f64, f64)| {
        let l = (s.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min) - cl) / cw;
        let r = (s.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max) - cl) / cw;
        let t = (s.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min) - ct) / ch;
        let b = (s.iter().map(|p| p[1]).fold(f64::NEG_INFINITY, f64::max) - ct) / ch;
        (l, t, r, b)
    };
    let norm_pt =
        |p: [f64; 2], (cl, ct, cw, ch): (f64, f64, f64, f64)| ((p[0] - cl) / cw, (p[1] - ct) / ch);
    let is_huo_4 = |slice: &[Vec<[f64; 2]>]| -> bool {
        if slice.len() != 4 {
            return false;
        }
        let nb = norm_box(slice);
        let ld = sbox(&slice[0], nb);
        let (ld0x, ld0y) = norm_pt(*slice[0].first().unwrap(), nb);
        let (ld1x, ld1y) = norm_pt(*slice[0].last().unwrap(), nb);
        let up = sbox(&slice[1], nb);
        let (up0x, up0y) = norm_pt(*slice[1].first().unwrap(), nb);
        let (up1x, up1y) = norm_pt(*slice[1].last().unwrap(), nb);
        let cp = sbox(&slice[2], nb);
        let (cp0x, cp0y) = norm_pt(*slice[2].first().unwrap(), nb);
        let (cp1x, cp1y) = norm_pt(*slice[2].last().unwrap(), nb);
        let na = sbox(&slice[3], nb);
        let (na0x, na0y) = norm_pt(*slice[3].first().unwrap(), nb);
        let (na1x, na1y) = norm_pt(*slice[3].last().unwrap(), nb);
        ld.0 <= cp0x - 0.10
            && ld.2 <= 0.56
            && ld.3 <= 0.66
            && ld1y > ld0y + 0.08
            && ld1x >= ld0x - 0.04
            && up.0 >= 0.55
            && up.3 <= 0.72
            && up0x > up1x + 0.10
            && up1y > up0y + 0.06
            && cp.1 <= 0.12
            && cp.3 >= 0.86
            && cp0x > cp1x + 0.25
            && cp1y > cp0y + 0.70
            && na.0 >= 0.44
            && na.3 >= 0.74
            && na1x > na0x + 0.06
            && na1y > na0y + 0.10
    };
    let assert_huo_4 = |slice: &[Vec<[f64; 2]>], label: &str| {
        assert!(
            is_huo_4(slice),
            "{label} expected Rule 0a-8 [left_dot, ur_pie, center_pie, lr_na], got {:?}",
            slice
                .iter()
                .map(|s| {
                    let nb = norm_box(slice);
                    (
                        sbox(s, nb),
                        norm_pt(*s.first().unwrap(), nb),
                        norm_pt(*s.last().unwrap(), nb),
                    )
                })
                .collect::<Vec<_>>()
        );
    };

    let targets: Vec<char> = "火灯烧炒煤炮烟烦燥伙灶灿烂烤烘灭灾灵炎秋木禾米水永求衣表少小州心必示"
        .chars()
        .collect();
    let batch_text = targets
        .iter()
        .map(char::to_string)
        .collect::<Vec<_>>()
        .join("\n---\n");

    for px in [64.0f32, 80.0f32] {
        let pages = run_pages(batch_text.clone(), px, 7, false);
        assert_eq!(pages.len(), targets.len());
        let by_ch = |c: char| &pages[targets.iter().position(|&x| x == c).unwrap()];

        if px == 64.0 {
            for ch in ['灯', '烧', '烦'] {
                let st = by_ch(ch);
                assert!(st.len() >= 6, "{ch} ({px}px) len={}", st.len());
                assert_huo_4(&st[0..4], &format!("{ch} ({px}px)"));
            }
            let mie = by_ch('灭');
            assert_eq!(mie.len(), 5, "灭 ({px}px) expected 5 strokes");
            let mb = norm_box(mie);
            let b0 = sbox(&mie[0], mb);
            assert!(
                b0.2 - b0.0 >= 0.75 && b0.3 <= 0.16,
                "灭 ({px}px) #0 top bar, got {b0:?}"
            );
            assert_huo_4(&mie[1..5], "灭 (64px) lower 火");
        } else {
            let huo = by_ch('火');
            assert_eq!(huo.len(), 4, "火 ({px}px) expected 4 strokes");
            assert_huo_4(huo, "火 (80px)");
            for ch in ['灯', '烧', '炮', '烘'] {
                let st = by_ch(ch);
                assert!(st.len() >= 6, "{ch} ({px}px) len={}", st.len());
                assert_huo_4(&st[0..4], &format!("{ch} ({px}px)"));
            }
        }

        // Stronger negative-control checks: neither trigger Rule 0a-8's 4-stroke prefix nor lose canonical lead strokes.
        for neg in ['木', '禾', '米', '水', '少', '小', '州', '心', '示'] {
            let st = by_ch(neg);
            assert!(st.len() >= 3, "{neg} ({px}px) unexpected len={}", st.len());
            assert!(
                !is_huo_4(&st[0..st.len().min(4)]),
                "{neg} ({px}px) negative control must not match Rule 0a-8 prefix"
            );
            let nb = norm_box(st);
            let b0 = sbox(&st[0], nb);
            let p0 = norm_pt(*st[0].first().unwrap(), nb);
            let p1 = norm_pt(*st[0].last().unwrap(), nb);
            match neg {
                '少' | '小' => assert!(
                    b0.1 <= 0.04 && b0.3 >= 0.55 && b0.0 >= 0.22,
                    "{neg} ({px}px) #0 must remain center vertical stem, got {b0:?}"
                ),
                '禾' | '示' => assert!(
                    b0.1 <= 0.04 && b0.3 <= 0.20 && (b0.2 - b0.0) >= 0.50,
                    "{neg} ({px}px) #0 must remain top stroke, got {b0:?}"
                ),
                '心' => {
                    let b1 = sbox(&st[1], nb);
                    let b2 = sbox(&st[2], nb);
                    assert!(
                        p1.0 < p0.0 && b1.3 <= 0.25 && (b2.2 - b2.0) >= 0.45 && b2.3 >= 0.90,
                        "心 ({px}px) expected down-left dot + upper dot + wide 卧钩, got #0=({p0:?}->{p1:?}) #1={b1:?} #2={b2:?}"
                    );
                }
                '州' => {
                    let b1 = sbox(&st[1], nb);
                    assert!(
                        p1.0 < p0.0 && b1.3 >= 0.65,
                        "州 ({px}px) expected down-left dot + tall stem, got #0=({p0:?}->{p1:?}) #1={b1:?}"
                    );
                }
                _ => {}
            }
        }
    }

    // Also verify `--margin-mm 14` exact adaptive canvas (`1036×420`) covers standalone `火 64px` and `炒`/`煤`/`灿`/`烤`/`灭`/`灯 80px`.
    let p64 = run_pages(batch_text.clone(), 64.0, 7, true);
    let huo64 = &p64[targets.iter().position(|&x| x == '火').unwrap()];
    assert_eq!(huo64.len(), 4, "火 (64px, m14) expected 4 strokes");
    assert_huo_4(huo64, "火 (64px, m14)");

    let p80 = run_pages(batch_text, 80.0, 7, true);
    let by80 = |c: char| &p80[targets.iter().position(|&x| x == c).unwrap()];
    for ch in ['炒', '煤', '灿', '烤'] {
        let st = by80(ch);
        assert!(st.len() >= 8, "{ch} (80px, m14) len={}", st.len());
        assert_huo_4(&st[0..4], &format!("{ch} (80px, m14)"));
    }
    let mie80 = by80('灭');
    assert_eq!(mie80.len(), 5, "灭 (80px, m14) expected 5 strokes");
    assert_huo_4(&mie80[1..5], "灭 (80px, m14) lower 火");
    let deng = by80('灯');
    assert_eq!(deng.len(), 7, "灯 (80px, m14) expected 7 strokes with stub");
    assert_huo_4(
        &[
            deng[0].clone(),
            deng[2].clone(),
            deng[3].clone(),
            deng[4].clone(),
        ],
        "灯 (80px, m14, stub #1)",
    );
}

#[test]
fn rule_0a9_ma_compounds_real_font_order() {
    use handwriting_core::writerstudio::{Compensation, Mode, Options, generate};
    use handwriting_core::{
        Cancellation, FontBook, LayoutStyle, Limits, Parameters, RenderRequest,
    };
    use serde_json::Value;
    use std::path::Path;

    let font_path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/font_assets/霞鹜文楷.ttf");
    let font_bytes = std::fs::read(&font_path).expect("bundled LXGW WenKai font");
    let fonts = FontBook::new(&font_bytes, &[]).expect("load FontBook");

    let run_pages =
        |text: String, font_size: f32, seed: u64, margin_14mm: bool| -> Vec<Vec<Vec<[f64; 2]>>> {
            let params = if margin_14mm {
                let scale = 1036.0f32 / 1000.0;
                Parameters {
                    width: Some(1036),
                    height: Some(420),
                    font_size: font_size * scale,
                    line_spacing: (font_size * 1.9).round() * scale,
                    left_margin: 98.0,
                    right_margin: 98.0,
                    top_margin: 98.0,
                    bottom_margin: 98.0,
                    layout_style: LayoutStyle::Homework,
                    strikethrough_probability: 0.0,
                    seed,
                    preview: false,
                    ..Parameters::default()
                }
            } else {
                Parameters {
                    width: Some(1000),
                    height: Some(405),
                    font_size,
                    line_spacing: (font_size * 1.9).round(),
                    layout_style: LayoutStyle::Homework,
                    strikethrough_probability: 0.0,
                    seed,
                    preview: false,
                    ..Parameters::default()
                }
            };
            let options = Options {
                width_mm: 148.0,
                pen_mm: 0.35,
                compensation: Compensation::Off,
                mode: Mode::Hybrid,
                dot_dab: false,
                page: None,
            };
            let req = RenderRequest {
                text,
                params,
                fonts: fonts.clone(),
                limits: Limits::default(),
                background: None,
                extra_backgrounds: Vec::new(),
            };
            let book = generate(&req, options, &Cancellation::default(), |_| Ok(())).unwrap();
            let mut buf = Vec::new();
            book.write_plotter_json(&mut buf, &Cancellation::default())
                .unwrap();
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
                        .filter(|s| s["kind"] != "extra")
                        .map(|s| {
                            s["pts"]
                                .as_array()
                                .unwrap()
                                .iter()
                                .map(|p| [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()])
                                .collect::<Vec<_>>()
                        })
                        .filter(|pts| pts.len() >= 2)
                        .collect()
                })
                .collect()
        };

    let norm_box = |sts: &[Vec<[f64; 2]>]| {
        let (mut l, mut t, mut r, mut b) = (
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        );
        for p in sts.iter().flat_map(|s| s.iter()) {
            l = l.min(p[0]);
            t = t.min(p[1]);
            r = r.max(p[0]);
            b = b.max(p[1]);
        }
        (l, t, (r - l).max(1e-6), (b - t).max(1e-6))
    };
    let sbox = |s: &[[f64; 2]], (cl, ct, cw, ch): (f64, f64, f64, f64)| {
        let l = (s.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min) - cl) / cw;
        let r = (s.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max) - cl) / cw;
        let t = (s.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min) - ct) / ch;
        let b = (s.iter().map(|p| p[1]).fold(f64::NEG_INFINITY, f64::max) - ct) / ch;
        (l, t, r, b)
    };
    // Assert `底横/提` is the final stroke of a 3-stroke `马`/`马字旁` prefix, after the
    // full-height `竖折折钩` (Case A) or lower-right `折钩` (Case B) reaching y >= 0.90.
    let is_ma_prefix = |slice: &[Vec<[f64; 2]>]| -> bool {
        if slice.len() != 3 {
            return false;
        }
        let nb = norm_box(slice);
        let b0 = sbox(&slice[0], nb);
        let b1 = sbox(&slice[1], nb);
        let b2 = sbox(&slice[2], nb);
        let case_a = b0.1 <= 0.14
            && b0.3 >= 0.28
            && b0.3 <= 0.68
            && (b0.2 - b0.0) >= 0.42
            && (b0.3 - b0.1) >= 0.22
            && b1.1 >= b0.1 + 0.04
            && b1.3 >= 0.88
            && (b1.3 - b1.1) >= 0.56
            && b2.0 <= 0.20
            && (b2.2 - b2.0) >= 0.55
            && (b2.3 - b2.1) <= 0.36
            && b2.1 >= 0.52;
        let case_b = b0.1 <= 0.08
            && b0.3 >= 0.44
            && b0.3 <= 0.64
            && (b0.2 - b0.0) >= 0.54
            && b1.1 >= b0.3 - 0.12
            && b1.3 >= 0.92
            && (b1.3 - b1.1) >= 0.36
            && b1.0 >= 0.34
            && b2.0 <= 0.28
            && (b2.2 - b2.0) >= 0.50
            && (b2.3 - b2.1) <= 0.36
            && b2.1 >= 0.54
            && b2.3 <= b1.3 - 0.06;
        case_a || case_b
    };
    let assert_ma_3 = |slice: &[Vec<[f64; 2]>], label: &str| {
        assert!(
            is_ma_prefix(slice),
            "{label} expected Rule 0a-9 [hz/uhz, szzg/lhk, ti], got {:?}",
            slice
                .iter()
                .map(|s| sbox(s, norm_box(slice)))
                .collect::<Vec<_>>()
        );
    };

    let targets: Vec<char> =
        "马妈骂驱驰骑验驻驶骄骗骆骏骚驴驯驳驼驾鸟乌鸣鸡鸭岛弓引强张乃及母舟勺包句写与亏专"
            .chars()
            .collect();
    let batch_text = targets
        .iter()
        .map(char::to_string)
        .collect::<Vec<_>>()
        .join("\n---\n");

    // 1. Default margins (`1000×405`), `64px` and `80px`, `seed=7`.
    let p64 = run_pages(batch_text.clone(), 64.0, 7, false);
    let by64 = |c: char| &p64[targets.iter().position(|&x| x == c).unwrap()];
    assert_ma_3(by64('马'), "马 (64px)");
    for ch in ['驱', '驶'] {
        let st = by64(ch);
        assert!(st.len() >= 6, "{ch} (64px) len={}", st.len());
        assert_ma_3(&st[0..3], &format!("{ch} (64px)"));
    }

    let p80 = run_pages(batch_text.clone(), 80.0, 7, false);
    let by80 = |c: char| &p80[targets.iter().position(|&x| x == c).unwrap()];
    for ch in ['驰', '驶'] {
        let st = by80(ch);
        assert!(st.len() >= 6, "{ch} (80px) len={}", st.len());
        assert_ma_3(&st[0..3], &format!("{ch} (80px)"));
    }
    // `驱 80px` splits upper `hz` into 2 segments ([0] top bar + [1] right vertical), then szzg [2], ti [3].
    let qu80 = by80('驱');
    assert!(qu80.len() >= 6, "驱 (80px) len={}", qu80.len());
    let qb = norm_box(&qu80[0..4]);
    assert!(
        sbox(&qu80[2], qb).3 >= 0.90
            && sbox(&qu80[3], qb).1 >= 0.52
            && sbox(&qu80[3], qb).3 <= 0.85,
        "驱 (80px) expected split hz + szzg (#2) + ti (#3), got {:?}",
        qu80[0..4].iter().map(|s| sbox(s, qb)).collect::<Vec<_>>()
    );
    // `骗 80px` splits `szzg` into [1]+[2], then `ti` last at [3].
    let pian80 = by80('骗');
    assert!(pian80.len() >= 8, "骗 (80px) len={}", pian80.len());
    let pb = norm_box(&pian80[0..4]);
    assert!(
        sbox(&pian80[2], pb).3 >= 0.90
            && sbox(&pian80[3], pb).1 >= 0.55
            && sbox(&pian80[3], pb).3 <= 0.85,
        "骗 (80px) expected hz + szzg (#1..#2) + ti (#3), got {:?}",
        pian80[0..4].iter().map(|s| sbox(s, pb)).collect::<Vec<_>>()
    );

    // Negative controls across both sizes.
    for (label, pages) in [("64px", &p64), ("80px", &p80)] {
        for neg in [
            '鸟', '乌', '弓', '引', '强', '张', '与', '亏', '写', '母', '包', '句',
        ] {
            let st = &pages[targets.iter().position(|&x| x == neg).unwrap()];
            assert!(st.len() >= 2, "{neg} ({label}) unexpected len={}", st.len());
            assert!(
                !is_ma_prefix(&st[0..st.len().min(3)]),
                "{neg} ({label}) negative control must not match Rule 0a-9 prefix"
            );
        }
    }

    // 2. Adaptive `14mm` canvas (`1036×420`), `64px` and `80px`, `seed=7`.
    let p64m = run_pages(batch_text.clone(), 64.0, 7, true);
    for ch in ['驱', '驶', '驯'] {
        let st = &p64m[targets.iter().position(|&x| x == ch).unwrap()];
        assert!(st.len() >= 6, "{ch} (64px, m14) len={}", st.len());
        assert_ma_3(&st[0..3], &format!("{ch} (64px, m14)"));
    }

    let p80m = run_pages(batch_text, 80.0, 7, true);
    let qu80m = &p80m[targets.iter().position(|&x| x == '驱').unwrap()];
    assert!(qu80m.len() >= 6, "驱 (80px, m14) len={}", qu80m.len());
    let qmb = norm_box(&qu80m[0..4]);
    assert!(
        sbox(&qu80m[2], qmb).3 >= 0.90
            && sbox(&qu80m[3], qmb).1 >= 0.55
            && sbox(&qu80m[3], qmb).3 <= 0.85,
        "驱 (80px, m14) expected split hz + lhk (#2) + ti (#3), got {:?}",
        qu80m[0..4].iter().map(|s| sbox(s, qmb)).collect::<Vec<_>>()
    );
    let xun80m = &p80m[targets.iter().position(|&x| x == '驯').unwrap()];
    assert!(xun80m.len() >= 5, "驯 (80px, m14) len={}", xun80m.len());
    assert_ma_3(&xun80m[0..3], "驯 (80px, m14)");
}

#[test]
fn rule_0a10_jin_compounds_real_font_order() {
    use handwriting_core::writerstudio::{Compensation, Mode, Options, generate};
    use handwriting_core::{
        Cancellation, FontBook, LayoutStyle, Limits, Parameters, RenderRequest,
    };
    use serde_json::Value;
    use std::path::Path;

    let font_path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/font_assets/霞鹜文楷.ttf");
    let font_bytes = std::fs::read(&font_path).expect("bundled LXGW WenKai font");
    let fonts = FontBook::new(&font_bytes, &[]).expect("load FontBook");

    let run_pages =
        |text: String, font_size: f32, seed: u64, margin_14mm: bool| -> Vec<Vec<Vec<[f64; 2]>>> {
            let params = if margin_14mm {
                let scale = 1036.0f32 / 1000.0;
                Parameters {
                    width: Some(1036),
                    height: Some(420),
                    font_size: font_size * scale,
                    line_spacing: (font_size * 1.9).round() * scale,
                    left_margin: 98.0,
                    right_margin: 98.0,
                    top_margin: 98.0,
                    bottom_margin: 98.0,
                    layout_style: LayoutStyle::Homework,
                    strikethrough_probability: 0.0,
                    seed,
                    preview: false,
                    ..Parameters::default()
                }
            } else {
                Parameters {
                    width: Some(1000),
                    height: Some(405),
                    font_size,
                    line_spacing: (font_size * 1.9).round(),
                    layout_style: LayoutStyle::Homework,
                    strikethrough_probability: 0.0,
                    seed,
                    preview: false,
                    ..Parameters::default()
                }
            };
            let options = Options {
                width_mm: 148.0,
                pen_mm: 0.35,
                compensation: Compensation::Off,
                mode: Mode::Hybrid,
                dot_dab: false,
                page: None,
            };
            let req = RenderRequest {
                text,
                params,
                fonts: fonts.clone(),
                limits: Limits::default(),
                background: None,
                extra_backgrounds: Vec::new(),
            };
            let book = generate(&req, options, &Cancellation::default(), |_| Ok(())).unwrap();
            let mut buf = Vec::new();
            book.write_plotter_json(&mut buf, &Cancellation::default())
                .unwrap();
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
                        .filter(|s| s["kind"] != "extra")
                        .map(|s| {
                            s["pts"]
                                .as_array()
                                .unwrap()
                                .iter()
                                .map(|p| [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()])
                                .collect::<Vec<_>>()
                        })
                        .filter(|pts| pts.len() >= 2)
                        .collect()
                })
                .collect()
        };

    let norm_box = |sts: &[Vec<[f64; 2]>]| {
        let (mut l, mut t, mut r, mut b) = (
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        );
        for p in sts.iter().flat_map(|s| s.iter()) {
            l = l.min(p[0]);
            t = t.min(p[1]);
            r = r.max(p[0]);
            b = b.max(p[1]);
        }
        (l, t, (r - l).max(1e-6), (b - t).max(1e-6))
    };
    let sbox = |s: &[[f64; 2]], (cl, ct, cw, ch): (f64, f64, f64, f64)| {
        let l = (s.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min) - cl) / cw;
        let r = (s.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max) - cl) / cw;
        let t = (s.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min) - ct) / ch;
        let b = (s.iter().map(|p| p[1]).fold(f64::NEG_INFINITY, f64::max) - ct) / ch;
        (l, t, r, b)
    };
    let is_jin_4 = |slice: &[Vec<[f64; 2]>]| -> bool {
        if slice.len() != 4 {
            return false;
        }
        let nb = norm_box(slice);
        let tp = sbox(&slice[0], nb);
        let ls = sbox(&slice[1], nb);
        let mb = sbox(&slice[2], nb);
        let rs = sbox(&slice[3], nb);
        tp.1 <= 0.12
            && tp.3 <= 0.36
            && (tp.2 - tp.0) >= 0.32
            && (tp.3 - tp.1) <= 0.30
            && ls.0 <= 0.24
            && ls.2 <= 0.56
            && ls.1 >= tp.1 + 0.06
            && ls.3 >= 0.78
            && (ls.3 - ls.1) >= 0.55
            && mb.0 >= 0.12
            && mb.0 <= ls.2 + 0.12
            && mb.2 >= 0.88
            && (mb.2 - mb.0) >= 0.42
            && (mb.3 - mb.1) <= 0.18
            && mb.1 >= 0.26
            && mb.3 <= 0.62
            && rs.1 >= mb.1 - 0.08
            && rs.1 <= mb.3 + 0.10
            && rs.3 >= 0.86
            && (rs.3 - rs.1) >= 0.42
            && (rs.2 - rs.0) <= 0.24
    };
    let assert_jin_4 = |slice: &[Vec<[f64; 2]>], label: &str| {
        assert!(
            is_jin_4(slice),
            "{label} expected Rule 0a-10 [top_pie, left_shupie, mid_bar, right_stem], got {:?}",
            slice
                .iter()
                .map(|s| sbox(s, norm_box(slice)))
                .collect::<Vec<_>>()
        );
    };

    let targets: Vec<char> = "斤斯新祈断斧斩折听近欣所斥芹匠厂广反后盾户尺尸毛手千升牛生失矢"
        .chars()
        .collect();
    let batch_text = targets
        .iter()
        .map(char::to_string)
        .collect::<Vec<_>>()
        .join("\n---\n");

    let p64 = run_pages(batch_text.clone(), 64.0, 7, false);
    let by64 = |c: char| &p64[targets.iter().position(|&x| x == c).unwrap()];
    assert_jin_4(&by64('斩')[6..10], "斩 (64px)");
    assert_jin_4(&by64('所')[4..8], "所 (64px)");

    let p80 = run_pages(batch_text.clone(), 80.0, 7, false);
    let by80 = |c: char| &p80[targets.iter().position(|&x| x == c).unwrap()];
    for (ch, range) in [
        ('新', 8..12),
        ('祈', 4..8),
        ('折', 4..8),
        ('听', 3..7),
        ('近', 3..7),
        ('欣', 0..4),
        ('所', 4..8),
        ('匠', 1..5),
    ] {
        assert_jin_4(&by80(ch)[range], &format!("{ch} (80px)"));
    }

    for (label, pages) in [("64px", &p64), ("80px", &p80)] {
        for neg in [
            '厂', '广', '反', '后', '盾', '户', '尺', '尸', '毛', '手', '千', '升', '牛', '生',
            '失', '矢',
        ] {
            let st = &pages[targets.iter().position(|&x| x == neg).unwrap()];
            assert!(
                !is_jin_4(&st[0..st.len().min(4)]),
                "{neg} ({label}) negative control must not match Rule 0a-10"
            );
        }
    }

    let p64m = run_pages(batch_text.clone(), 64.0, 7, true);
    let by64m = |c: char| &p64m[targets.iter().position(|&x| x == c).unwrap()];
    assert_jin_4(&by64m('斩')[6..10], "斩 (64px, m14)");
    assert_jin_4(&by64m('近')[3..7], "近 (64px, m14)");

    let p80m = run_pages(batch_text, 80.0, 7, true);
    let by80m = |c: char| &p80m[targets.iter().position(|&x| x == c).unwrap()];
    for (ch, range) in [('新', 9..13), ('斧', 5..9), ('近', 4..8), ('匠', 1..5)] {
        assert_jin_4(&by80m(ch)[range], &format!("{ch} (80px, m14)"));
    }
}

#[test]
fn rule_0a11_niu_and_sheng_compounds_real_font_order() {
    use handwriting_core::writerstudio::{Compensation, Mode, Options, generate};
    use handwriting_core::{
        Cancellation, FontBook, LayoutStyle, Limits, Parameters, RenderRequest,
    };
    use serde_json::Value;
    use std::path::Path;

    let font_path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/font_assets/霞鹜文楷.ttf");
    let font_bytes = std::fs::read(&font_path).expect("bundled LXGW WenKai font");
    let fonts = FontBook::new(&font_bytes, &[]).expect("load FontBook");

    let run_pages =
        |text: String, font_size: f32, seed: u64, margin_14mm: bool| -> Vec<Vec<Vec<[f64; 2]>>> {
            let params = if margin_14mm {
                let scale = 1036.0f32 / 1000.0;
                Parameters {
                    width: Some(1036),
                    height: Some(420),
                    font_size: font_size * scale,
                    line_spacing: (font_size * 1.9).round() * scale,
                    left_margin: 98.0,
                    right_margin: 98.0,
                    top_margin: 98.0,
                    bottom_margin: 98.0,
                    layout_style: LayoutStyle::Homework,
                    strikethrough_probability: 0.0,
                    seed,
                    preview: false,
                    ..Parameters::default()
                }
            } else {
                Parameters {
                    width: Some(1000),
                    height: Some(405),
                    font_size,
                    line_spacing: (font_size * 1.9).round(),
                    layout_style: LayoutStyle::Homework,
                    strikethrough_probability: 0.0,
                    seed,
                    preview: false,
                    ..Parameters::default()
                }
            };
            let options = Options {
                width_mm: 148.0,
                pen_mm: 0.35,
                compensation: Compensation::Off,
                mode: Mode::Hybrid,
                dot_dab: false,
                page: None,
            };
            let req = RenderRequest {
                text,
                params,
                fonts: fonts.clone(),
                limits: Limits::default(),
                background: None,
                extra_backgrounds: Vec::new(),
            };
            let book = generate(&req, options, &Cancellation::default(), |_| Ok(())).unwrap();
            let mut buf = Vec::new();
            book.write_plotter_json(&mut buf, &Cancellation::default())
                .unwrap();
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
                        .filter(|s| s["kind"] != "extra")
                        .map(|s| {
                            s["pts"]
                                .as_array()
                                .unwrap()
                                .iter()
                                .map(|p| [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()])
                                .collect::<Vec<_>>()
                        })
                        .filter(|pts| pts.len() >= 2)
                        .collect()
                })
                .collect()
        };

    let norm_box = |sts: &[Vec<[f64; 2]>]| {
        let (mut l, mut t, mut r, mut b) = (
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        );
        for p in sts.iter().flat_map(|s| s.iter()) {
            l = l.min(p[0]);
            t = t.min(p[1]);
            r = r.max(p[0]);
            b = b.max(p[1]);
        }
        (l, t, (r - l).max(1e-6), (b - t).max(1e-6))
    };
    let sbox = |s: &[[f64; 2]], (cl, ct, cw, ch): (f64, f64, f64, f64)| {
        let l = (s.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min) - cl) / cw;
        let r = (s.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max) - cl) / cw;
        let t = (s.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min) - ct) / ch;
        let b = (s.iter().map(|p| p[1]).fold(f64::NEG_INFINITY, f64::max) - ct) / ch;
        (l, t, r, b)
    };
    let is_niu_4 = |slice: &[Vec<[f64; 2]>]| -> bool {
        if slice.len() != 4 {
            return false;
        }
        let nb = norm_box(slice);
        let pie = sbox(&slice[0], nb);
        let ub = sbox(&slice[1], nb);
        let lb = sbox(&slice[2], nb);
        let stem = sbox(&slice[3], nb);
        pie.0 <= 0.20
            && pie.2 <= 0.42
            && pie.1 <= 0.30
            && pie.3 >= 0.34
            && pie.3 <= 0.72
            && ub.0 >= pie.0 + 0.06
            && ub.0 <= pie.2 + 0.10
            && ub.2 >= 0.68
            && ub.2 <= 0.97
            && (ub.3 - ub.1) <= 0.16
            && lb.0 <= 0.14
            && lb.2 >= 0.95
            && (lb.2 - lb.0) >= 0.80
            && lb.3 <= 0.74
            && stem.1 <= 0.10
            && stem.1 <= ub.1 - 0.10
            && stem.3 >= 0.95
            && stem.3 >= lb.3 + 0.22
            && (stem.2 - stem.0) <= 0.20
    };
    let is_niu_side_b1 = |slice: &[Vec<[f64; 2]>]| -> bool {
        if slice.len() != 4 {
            return false;
        }
        let nb = norm_box(slice);
        let pie = sbox(&slice[0], nb);
        let ub = sbox(&slice[1], nb);
        let stem = sbox(&slice[2], nb);
        let ti = sbox(&slice[3], nb);
        nb.3 >= 1.30 * nb.2
            && pie.0 <= 0.20
            && pie.2 <= 0.45
            && ub.0 >= pie.0 + 0.08
            && ub.2 >= 0.84
            && stem.1 <= 0.08
            && stem.3 >= 0.95
            && (stem.2 - stem.0) <= 0.28
            && ti.0 <= 0.14
            && ti.2 >= stem.0 - 0.06
            && ti.3 <= 0.82
    };
    let is_niu_side_b2 = |slice: &[Vec<[f64; 2]>]| -> bool {
        if slice.len() != 5 {
            return false;
        }
        let nb = norm_box(slice);
        let pie = sbox(&slice[0], nb);
        let ub = sbox(&slice[1], nb);
        let stem = sbox(&slice[2], nb);
        let lti = sbox(&slice[3], nb);
        let rti = sbox(&slice[4], nb);
        nb.3 >= 1.30 * nb.2
            && pie.0 <= 0.20
            && pie.2 <= 0.45
            && ub.0 >= pie.0 + 0.08
            && ub.2 >= 0.84
            && stem.1 <= 0.08
            && stem.3 >= 0.95
            && lti.0 <= 0.10
            && lti.2 >= stem.0 - 0.06
            && rti.0 >= stem.0 - 0.04
            && rti.2 >= stem.2 + 0.12
    };
    let is_niu_side_b3 = |slice: &[Vec<[f64; 2]>]| -> bool {
        if slice.len() != 5 {
            return false;
        }
        let nb = norm_box(slice);
        let pie = sbox(&slice[0], nb);
        let ub = sbox(&slice[1], nb);
        let us = sbox(&slice[2], nb);
        let ls = sbox(&slice[3], nb);
        let ti = sbox(&slice[4], nb);
        nb.3 >= 1.30 * nb.2
            && pie.0 <= 0.20
            && pie.2 <= 0.45
            && ub.0 >= pie.0 + 0.08
            && ub.2 >= 0.84
            && us.1 <= 0.08
            && ls.3 >= 0.95
            && ti.0 <= 0.12
            && ti.2 >= 0.92
            && ti.3 <= 0.84
    };
    let is_sheng_5 = |slice: &[Vec<[f64; 2]>]| -> bool {
        if slice.len() != 5 {
            return false;
        }
        let nb = norm_box(slice);
        let pie = sbox(&slice[0], nb);
        let ub = sbox(&slice[1], nb);
        let mb = sbox(&slice[2], nb);
        let stem = sbox(&slice[3], nb);
        let bb = sbox(&slice[4], nb);
        pie.0 <= 0.20
            && pie.2 <= 0.38
            && ub.0 >= pie.0 + 0.06
            && ub.2 >= 0.74
            && ub.2 <= 0.96
            && mb.0 >= 0.12
            && mb.2 >= 0.70
            && mb.2 <= 0.96
            && stem.1 <= 0.08
            && stem.3 >= 0.88
            && bb.0 <= 0.06
            && bb.2 >= 0.96
            && bb.1 >= 0.86
    };

    let targets: Vec<char> =
        "牛牟牢牵件解犁物特牧牲牺牡牯生姓胜笙午失矢朱禾木千升手毛丰王土士年开井半平干于寸才告"
            .chars()
            .collect();
    let batch_text = targets
        .iter()
        .map(char::to_string)
        .collect::<Vec<_>>()
        .join("\n---\n");

    let p64 = run_pages(batch_text.clone(), 64.0, 7, false);
    let by64 = |c: char| &p64[targets.iter().position(|&x| x == c).unwrap()];
    assert!(is_niu_4(&by64('牛')[0..4]), "牛 (64px) Branch A");
    assert!(is_niu_side_b2(&by64('牧')[0..5]), "牧 (64px) Branch B2");
    assert!(is_niu_side_b1(&by64('牺')[0..4]), "牺 (64px) Branch B1");

    let p80 = run_pages(batch_text.clone(), 80.0, 7, false);
    let by80 = |c: char| &p80[targets.iter().position(|&x| x == c).unwrap()];
    assert!(is_niu_4(&by80('牛')[0..4]), "牛 (80px) Branch A");
    assert!(is_niu_side_b2(&by80('牧')[0..5]), "牧 (80px) Branch B2");
    assert!(is_niu_side_b3(&by80('牺')[0..5]), "牺 (80px) Branch B3");
    assert!(is_niu_side_b3(&by80('牡')[0..5]), "牡 (80px) Branch B3");

    let p64m = run_pages(batch_text.clone(), 64.0, 7, true);
    let by64m = |c: char| &p64m[targets.iter().position(|&x| x == c).unwrap()];
    assert!(is_niu_4(&by64m('牛')[0..4]), "牛 (64px, m14) Branch A");
    assert!(
        is_niu_side_b3(&by64m('特')[0..5]),
        "特 (64px, m14) Branch B3"
    );
    assert!(
        is_niu_side_b3(&by64m('牲')[0..5]),
        "牲 (64px, m14) Branch B3"
    );
    assert!(
        is_niu_side_b3(&by64m('牺')[0..5]),
        "牺 (64px, m14) Branch B3"
    );
    assert!(
        is_niu_side_b3(&by64m('牡')[0..5]),
        "牡 (64px, m14) Branch B3"
    );
    assert!(is_sheng_5(&by64m('胜')[4..9]), "胜 (64px, m14) Branch C");

    let p80m = run_pages(batch_text, 80.0, 7, true);
    let by80m = |c: char| &p80m[targets.iter().position(|&x| x == c).unwrap()];
    assert!(is_niu_4(&by80m('牛')[0..4]), "牛 (80px, m14) Branch A");
    assert!(is_niu_4(&by80m('件')[2..6]), "件 (80px, m14) Branch A");
    assert!(is_niu_4(&by80m('解')[9..13]), "解 (80px, m14) Branch A");
    assert!(
        is_niu_side_b2(&by80m('物')[0..5]),
        "物 (80px, m14) Branch B2"
    );
    assert!(
        is_niu_side_b3(&by80m('牧')[0..5]),
        "牧 (80px, m14) Branch B3"
    );
    assert!(
        is_niu_side_b3(&by80m('牲')[0..5]),
        "牲 (80px, m14) Branch B3"
    );

    // Sliding-window negative control check across all 24 negatives and all 4 configs.
    let negs: Vec<char> = "午失矢朱禾木千升手毛丰王土士年开井半平干于寸才告"
        .chars()
        .collect();
    for (label, pages) in [
        ("64px", &p64),
        ("80px", &p80),
        ("64px, m14", &p64m),
        ("80px, m14", &p80m),
    ] {
        for neg in &negs {
            let st = &pages[targets.iter().position(|x| x == neg).unwrap()];
            for w in st.windows(4) {
                assert!(
                    !is_niu_4(w) && !is_niu_side_b1(w),
                    "{neg} ({label}) negative control matched 4-stroke Rule 0a-11"
                );
            }
            for w in st.windows(5) {
                assert!(
                    !is_niu_side_b2(w) && !is_niu_side_b3(w) && !is_sheng_5(w),
                    "{neg} ({label}) negative control matched 5-stroke Rule 0a-11"
                );
            }
        }
    }
}

#[test]
fn rule_0a12_shi_compounds_real_font_order() {
    use handwriting_core::writerstudio::{Compensation, Mode, Options, generate};
    use handwriting_core::{
        Cancellation, FontBook, LayoutStyle, Limits, Parameters, RenderRequest,
    };
    use serde_json::Value;
    use std::path::Path;

    let font_path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/font_assets/霞鹜文楷.ttf");
    let font_bytes = std::fs::read(&font_path).expect("bundled LXGW WenKai font");
    let fonts = FontBook::new(&font_bytes, &[]).expect("load FontBook");

    let run_pages =
        |text: String, font_size: f32, seed: u64, margin_14mm: bool| -> Vec<Vec<Vec<[f64; 2]>>> {
            let params = if margin_14mm {
                let scale = 1036.0f32 / 1000.0;
                Parameters {
                    width: Some(1036),
                    height: Some(420),
                    font_size: font_size * scale,
                    line_spacing: (font_size * 1.9).round() * scale,
                    left_margin: 98.0,
                    right_margin: 98.0,
                    top_margin: 98.0,
                    bottom_margin: 98.0,
                    layout_style: LayoutStyle::Homework,
                    strikethrough_probability: 0.0,
                    seed,
                    preview: false,
                    ..Parameters::default()
                }
            } else {
                Parameters {
                    width: Some(1000),
                    height: Some(405),
                    font_size,
                    line_spacing: (font_size * 1.9).round(),
                    layout_style: LayoutStyle::Homework,
                    strikethrough_probability: 0.0,
                    seed,
                    preview: false,
                    ..Parameters::default()
                }
            };
            let options = Options {
                width_mm: 148.0,
                pen_mm: 0.35,
                compensation: Compensation::Off,
                mode: Mode::Hybrid,
                dot_dab: false,
                page: None,
            };
            let req = RenderRequest {
                text,
                params,
                fonts: fonts.clone(),
                limits: Limits::default(),
                background: None,
                extra_backgrounds: Vec::new(),
            };
            let book = generate(&req, options, &Cancellation::default(), |_| Ok(())).unwrap();
            let mut buf = Vec::new();
            book.write_plotter_json(&mut buf, &Cancellation::default())
                .unwrap();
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
                        .filter(|s| s["kind"] != "extra")
                        .map(|s| {
                            s["pts"]
                                .as_array()
                                .unwrap()
                                .iter()
                                .map(|p| [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()])
                                .collect::<Vec<_>>()
                        })
                        .filter(|pts| pts.len() >= 2)
                        .collect()
                })
                .collect()
        };

    let norm_box = |sts: &[Vec<[f64; 2]>]| {
        let (mut l, mut t, mut r, mut b) = (
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        );
        for p in sts.iter().flat_map(|s| s.iter()) {
            l = l.min(p[0]);
            t = t.min(p[1]);
            r = r.max(p[0]);
            b = b.max(p[1]);
        }
        (l, t, (r - l).max(1e-6), (b - t).max(1e-6))
    };
    let sbox = |s: &[[f64; 2]], (cl, ct, cw, ch): (f64, f64, f64, f64)| {
        let l = (s.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min) - cl) / cw;
        let r = (s.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max) - cl) / cw;
        let t = (s.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min) - ct) / ch;
        let b = (s.iter().map(|p| p[1]).fold(f64::NEG_INFINITY, f64::max) - ct) / ch;
        (l, t, r, b)
    };
    let is_shi_head = |slice: &[Vec<[f64; 2]>]| -> bool {
        if slice.len() < 4 {
            return false;
        }
        let nb = norm_box(slice);
        let tb = sbox(&slice[0], nb);
        let pie = sbox(&slice[1], nb);
        let lv = sbox(&slice[2], nb);
        let p0x = (slice[1][0][0] - nb.0) / nb.2;
        tb.1 <= 0.05
            && tb.3 <= 0.16
            && (tb.2 - tb.0) >= 0.68
            && pie.1 >= tb.1 + 0.01
            && (0.34..=0.72).contains(&p0x)
            && pie.0 <= 0.10
            && pie.3 >= 0.62
            && pie.3 <= 0.90
            && lv.0 >= 0.18
            && lv.0 <= pie.2 + 0.08
            && lv.1 >= 0.36
            && lv.3 >= 0.85
            && (lv.2 - lv.0) <= 0.26
    };
    let is_shi_k1 = |slice: &[Vec<[f64; 2]>]| -> bool {
        if slice.len() != 5 || !is_shi_head(slice) {
            return false;
        }
        let nb = norm_box(slice);
        let lv = sbox(&slice[2], nb);
        let hz = sbox(&slice[3], nb);
        let bb = sbox(&slice[4], nb);
        hz.0 >= lv.0 - 0.02 && hz.2 >= 0.78 && (hz.3 - hz.1) >= 0.12 && bb.1 >= 0.78 && bb.2 >= 0.76
    };
    let is_shi_k2 = |slice: &[Vec<[f64; 2]>]| -> bool {
        if slice.len() != 6 || !is_shi_head(slice) {
            return false;
        }
        let nb = norm_box(slice);
        let lv = sbox(&slice[2], nb);
        let ktb = sbox(&slice[3], nb);
        let rv = sbox(&slice[4], nb);
        let bb = sbox(&slice[5], nb);
        ktb.0 >= lv.0 - 0.02
            && ktb.2 >= 0.82
            && (ktb.3 - ktb.1) <= 0.14
            && rv.0 >= 0.72
            && rv.3 >= 0.76
            && bb.1 >= ktb.3 + 0.18
            && bb.1 >= 0.78
    };
    let is_shi_k3 = |slice: &[Vec<[f64; 2]>]| -> bool {
        if slice.len() != 4 || !is_shi_head(slice) {
            return false;
        }
        let nb = norm_box(slice);
        let lv = sbox(&slice[2], nb);
        let cf = sbox(&slice[3], nb);
        cf.0 >= lv.0 - 0.02 && cf.2 >= 0.76 && (cf.3 - cf.1) >= 0.36
    };

    let targets: Vec<char> =
        "石破研硅磁碳硫硝磷硬矿砂码砖确碎碗础碑右后布有百白古台叶名吉口日目田厂广压历厅原左在友"
            .chars()
            .collect();
    let batch_text = targets
        .iter()
        .map(char::to_string)
        .collect::<Vec<_>>()
        .join("\n---\n");

    let p64 = run_pages(batch_text.clone(), 64.0, 7, false);
    let by64 = |c: char| &p64[targets.iter().position(|&x| x == c).unwrap()];
    for ch in ['石', '破', '硅', '砖'] {
        assert!(is_shi_k1(&by64(ch)[0..5]), "{ch} (64px) K1");
    }

    let p80 = run_pages(batch_text.clone(), 80.0, 7, false);
    let by80 = |c: char| &p80[targets.iter().position(|&x| x == c).unwrap()];
    assert!(is_shi_k2(&by80('石')[0..6]), "石 (80px) K2");
    for ch in ['破', '硝', '硬', '砂', '碗'] {
        assert!(is_shi_k1(&by80(ch)[0..5]), "{ch} (80px) K1");
    }
    assert!(is_shi_k3(&by80('确')[0..4]), "确 (80px) K3");

    let p64m = run_pages(batch_text.clone(), 64.0, 7, true);
    let by64m = |c: char| &p64m[targets.iter().position(|&x| x == c).unwrap()];
    assert!(is_shi_k3(&by64m('硝')[0..4]), "硝 (64px, m14) K3");
    assert!(is_shi_k3(&by64m('确')[0..4]), "确 (64px, m14) K3");
    assert!(is_shi_k1(&by64m('碑')[0..5]), "碑 (64px, m14) K1");

    let p80m = run_pages(batch_text, 80.0, 7, true);
    let by80m = |c: char| &p80m[targets.iter().position(|&x| x == c).unwrap()];
    assert!(is_shi_k1(&by80m('破')[0..5]), "破 (80px, m14) K1");
    assert!(is_shi_k1(&by80m('矿')[0..5]), "矿 (80px, m14) K1");

    let negs: Vec<char> = "右后布有百白古台叶名吉口日目田厂广压历厅原左在友"
        .chars()
        .collect();
    for (label, pages) in [
        ("64px", &p64),
        ("80px", &p80),
        ("64px, m14", &p64m),
        ("80px, m14", &p80m),
    ] {
        for neg in &negs {
            let st = &pages[targets.iter().position(|x| x == neg).unwrap()];
            for w in st.windows(4) {
                assert!(
                    !is_shi_k3(w),
                    "{neg} ({label}) negative control matched K3 Rule 0a-12"
                );
            }
            for w in st.windows(5) {
                assert!(
                    !is_shi_k1(w),
                    "{neg} ({label}) negative control matched K1 Rule 0a-12"
                );
            }
            for w in st.windows(6) {
                assert!(
                    !is_shi_k2(w),
                    "{neg} ({label}) negative control matched K2 Rule 0a-12"
                );
            }
        }
    }
}

#[test]
fn rule_0a13_chong_compounds_real_font_order() {
    use handwriting_core::writerstudio::{Compensation, Mode, Options, generate};
    use handwriting_core::{
        Cancellation, FontBook, LayoutStyle, Limits, Parameters, RenderRequest,
    };
    use serde_json::Value;
    use std::path::Path;

    let font_path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/font_assets/霞鹜文楷.ttf");
    let font_bytes = std::fs::read(&font_path).expect("bundled LXGW WenKai font");
    let fonts = FontBook::new(&font_bytes, &[]).expect("load FontBook");

    let run_pages =
        |text: String, font_size: f32, seed: u64, margin_14mm: bool| -> Vec<Vec<Vec<[f64; 2]>>> {
            let params = if margin_14mm {
                let scale = 1036.0f32 / 1000.0;
                Parameters {
                    width: Some(1036),
                    height: Some(420),
                    font_size: font_size * scale,
                    line_spacing: (font_size * 1.9).round() * scale,
                    left_margin: 98.0,
                    right_margin: 98.0,
                    top_margin: 98.0,
                    bottom_margin: 98.0,
                    layout_style: LayoutStyle::Homework,
                    strikethrough_probability: 0.0,
                    seed,
                    preview: false,
                    ..Parameters::default()
                }
            } else {
                Parameters {
                    width: Some(1000),
                    height: Some(405),
                    font_size,
                    line_spacing: (font_size * 1.9).round(),
                    layout_style: LayoutStyle::Homework,
                    strikethrough_probability: 0.0,
                    seed,
                    preview: false,
                    ..Parameters::default()
                }
            };
            let options = Options {
                width_mm: 148.0,
                pen_mm: 0.35,
                compensation: Compensation::Off,
                mode: Mode::Hybrid,
                dot_dab: false,
                page: None,
            };
            let req = RenderRequest {
                text,
                params,
                fonts: fonts.clone(),
                limits: Limits::default(),
                background: None,
                extra_backgrounds: Vec::new(),
            };
            let book = generate(&req, options, &Cancellation::default(), |_| Ok(())).unwrap();
            let mut buf = Vec::new();
            book.write_plotter_json(&mut buf, &Cancellation::default())
                .unwrap();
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
                        .filter(|s| s["kind"] != "extra")
                        .map(|s| {
                            s["pts"]
                                .as_array()
                                .unwrap()
                                .iter()
                                .map(|p| [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()])
                                .collect::<Vec<_>>()
                        })
                        .filter(|pts| pts.len() >= 2)
                        .collect()
                })
                .collect()
        };

    let norm_box = |sts: &[Vec<[f64; 2]>]| {
        let (mut l, mut t, mut r, mut b) = (
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        );
        for p in sts.iter().flat_map(|s| s.iter()) {
            l = l.min(p[0]);
            t = t.min(p[1]);
            r = r.max(p[0]);
            b = b.max(p[1]);
        }
        (l, t, (r - l).max(1e-6), (b - t).max(1e-6))
    };
    let sbox = |s: &[[f64; 2]], (cl, ct, cw, ch): (f64, f64, f64, f64)| {
        let l = (s.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min) - cl) / cw;
        let r = (s.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max) - cl) / cw;
        let t = (s.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min) - ct) / ch;
        let b = (s.iter().map(|p| p[1]).fold(f64::NEG_INFINITY, f64::max) - ct) / ch;
        (l, t, r, b)
    };
    let check_chong_core = |slice: &[Vec<[f64; 2]>], allow_stub: bool| -> Option<usize> {
        let nb = norm_box(slice);
        let mut core = Vec::with_capacity(slice.len());
        let mut stubs = 0usize;
        for s in slice {
            let b = sbox(s, nb);
            if b.2 - b.0 <= 0.16 && b.3 - b.1 <= 0.08 {
                stubs += 1;
            } else {
                core.push(b);
            }
        }
        if (!allow_stub && stubs > 0) || stubs > 1 || !(4..=7).contains(&core.len()) {
            return None;
        }
        let n = core.len();
        let cv = core[n - 3];
        let ti = core[n - 2];
        let dot = core[n - 1];
        let tail_ok = cv.1 <= 0.08
            && (0.82..=0.99).contains(&cv.3)
            && cv.2 - cv.0 <= 0.26
            && ti.0 <= 0.10
            && ti.2 >= cv.2 + 0.12
            && ti.1 >= 0.74
            && ti.3 >= 0.92
            && dot.0 >= cv.2 + 0.08
            && dot.0 >= 0.52
            && dot.2 >= ti.2 - 0.12
            && dot.3 - dot.1 >= 0.11;
        if !tail_ok {
            return None;
        }
        let kou = &core[..n - 3];
        let (kl, kt, kr, kb) = kou.iter().fold(
            (
                f64::INFINITY,
                f64::INFINITY,
                f64::NEG_INFINITY,
                f64::NEG_INFINITY,
            ),
            |(l, t, r, b), x| (l.min(x.0), t.min(x.1), r.max(x.2), b.max(x.3)),
        );
        if !(kt >= cv.1 + 0.10
            && kt <= 0.42
            && kb <= ti.1 - 0.06
            && kb >= kt + 0.22
            && kb <= 0.76
            && kl <= cv.0 - 0.12
            && kr >= cv.2 + 0.12)
        {
            return None;
        }
        let is_lv = |lv: (f64, f64, f64, f64)| {
            lv.0 <= kl + 0.14
                && lv.2 <= cv.0 + 0.02
                && lv.2 - lv.0 <= 0.26
                && lv.1 >= kt - 0.02
                && lv.1 <= kt + 0.18
                && lv.3 >= kb - 0.16
                && lv.3 - lv.1 >= 0.22
        };
        let is_bb = |bb: (f64, f64, f64, f64), lv: (f64, f64, f64, f64)| {
            bb.0 >= lv.0 - 0.04
                && bb.0 <= lv.2 + 0.16
                && bb.2 >= kr - 0.20
                && bb.2 - bb.0 >= 0.40
                && bb.3 - bb.1 <= 0.14
                && bb.1 >= kt + 0.18
        };
        match kou.len() {
            1 if kou[0].2 - kou[0].0 >= 0.58 && kou[0].3 - kou[0].1 >= 0.22 => Some(0),
            2 if is_lv(kou[0])
                && kou[1].0 <= kou[0].2 + 0.14
                && kou[1].2 >= kr - 0.10
                && kou[1].2 - kou[1].0 >= 0.48
                && kou[1].3 - kou[1].1 >= 0.22 =>
            {
                Some(1)
            }
            3 if is_lv(kou[0])
                && kou[1].0 >= kou[0].0 - 0.06
                && kou[1].2 >= kr - 0.16
                && kou[1].2 - kou[1].0 >= 0.46
                && kou[1].3 - kou[1].1 >= 0.20
                && is_bb(kou[2], kou[0]) =>
            {
                Some(2)
            }
            4 if is_lv(kou[0])
                && kou[1].2 - kou[1].0 >= 0.42
                && kou[1].3 - kou[1].1 <= 0.14
                && kou[2].0 >= cv.2 + 0.08
                && kou[2].3 - kou[2].1 >= 0.20
                && is_bb(kou[3], kou[0])
                && kou[3].1 >= kou[1].3 + 0.16 =>
            {
                Some(3)
            }
            _ => None,
        }
    };

    let targets: Vec<char> =
        "虫虹虾蚁蛇蛋蛙蜂蝶螺蜡虽强融独触蚀蚊蝇蝉中串申甲由口日目田土工品吕贵遗车东本果束史吏更里重"
            .chars()
            .collect();
    let batch_text = targets
        .iter()
        .map(char::to_string)
        .collect::<Vec<_>>()
        .join("\n---\n");

    let p64 = run_pages(batch_text.clone(), 64.0, 7, false);
    let by64 = |c: char| &p64[targets.iter().position(|&x| x == c).unwrap()];
    assert_eq!(
        check_chong_core(&by64('虫')[0..5], false),
        Some(1),
        "虫 (64px) C1"
    );
    assert_eq!(
        check_chong_core(&by64('虽')[1..7], true),
        Some(1),
        "虽 (64px) C1+stub"
    );
    assert_eq!(
        check_chong_core(&by64('融')[10..14], false),
        Some(0),
        "融 (64px) C0"
    );
    assert_eq!(
        check_chong_core(&by64('蚊')[0..6], false),
        Some(2),
        "蚊 (64px) C2"
    );

    let p80 = run_pages(batch_text.clone(), 80.0, 7, false);
    let by80 = |c: char| &p80[targets.iter().position(|&x| x == c).unwrap()];
    assert_eq!(
        check_chong_core(&by80('蚁')[0..7], true),
        Some(2),
        "蚁 (80px) C2+stub"
    );
    assert_eq!(
        check_chong_core(&by80('蜡')[3..8], true),
        Some(0),
        "蜡 (80px) C0+stub"
    );
    assert_eq!(
        check_chong_core(&by80('融')[9..14], true),
        Some(0),
        "融 (80px) C0+stub"
    );
    assert_eq!(
        check_chong_core(&by80('触')[6..12], false),
        Some(2),
        "触 (80px) C2"
    );
    assert_eq!(
        check_chong_core(&by80('蚊')[0..6], false),
        Some(2),
        "蚊 (80px) C2"
    );
    assert_eq!(
        check_chong_core(&by80('蝇')[0..6], false),
        Some(2),
        "蝇 (80px) C2"
    );

    let p64m = run_pages(batch_text.clone(), 64.0, 7, true);
    let by64m = |c: char| &p64m[targets.iter().position(|&x| x == c).unwrap()];
    assert_eq!(
        check_chong_core(&by64m('虫')[0..6], false),
        Some(2),
        "虫 (64px, m14) C2"
    );
    assert_eq!(
        check_chong_core(&by64m('强')[6..12], false),
        Some(2),
        "强 (64px, m14) C2"
    );
    assert_eq!(
        check_chong_core(&by64m('融')[8..12], false),
        Some(0),
        "融 (64px, m14) C0"
    );
    assert_eq!(
        check_chong_core(&by64m('蚀')[4..11], true),
        Some(2),
        "蚀 (64px, m14) C2+stub"
    );

    let p80m = run_pages(batch_text, 80.0, 7, true);
    let by80m = |c: char| &p80m[targets.iter().position(|&x| x == c).unwrap()];
    assert_eq!(
        check_chong_core(&by80m('虫')[0..6], false),
        Some(2),
        "虫 (80px, m14) C2"
    );
    assert_eq!(
        check_chong_core(&by80m('虾')[0..5], false),
        Some(1),
        "虾 (80px, m14) C1"
    );
    assert_eq!(
        check_chong_core(&by80m('蚁')[0..5], true),
        Some(0),
        "蚁 (80px, m14) C0+stub"
    );
    assert_eq!(
        check_chong_core(&by80m('蜡')[3..9], true),
        Some(1),
        "蜡 (80px, m14) C1+stub"
    );
    assert_eq!(
        check_chong_core(&by80m('虽')[1..7], false),
        Some(2),
        "虽 (80px, m14) C2"
    );
    assert_eq!(
        check_chong_core(&by80m('强')[8..14], true),
        Some(1),
        "强 (80px, m14) C1+stub"
    );
    assert_eq!(
        check_chong_core(&by80m('融')[8..14], true),
        Some(1),
        "融 (80px, m14) C1+stub"
    );
    assert_eq!(
        check_chong_core(&by80m('蝇')[0..6], true),
        Some(1),
        "蝇 (80px, m14) C1+stub"
    );

    let negs: Vec<char> = "中串申甲由口日目田土工品吕贵遗车东本果束史吏更里重"
        .chars()
        .collect();
    for (label, pages) in [
        ("64px", &p64),
        ("80px", &p80),
        ("64px, m14", &p64m),
        ("80px, m14", &p80m),
    ] {
        for neg in &negs {
            let st = &pages[targets.iter().position(|x| x == neg).unwrap()];
            for win_len in 4..=8 {
                for w in st.windows(win_len) {
                    assert!(
                        check_chong_core(w, true).is_none(),
                        "{neg} ({label}) negative window(len={win_len}) matched Rule 0a-13"
                    );
                }
            }
        }
    }
}

#[test]
fn rule_0a14_bei_jian_ye_compounds_real_font_order() {
    use handwriting_core::writerstudio::{Compensation, Mode, Options, generate};
    use handwriting_core::{
        Cancellation, FontBook, LayoutStyle, Limits, Parameters, RenderRequest,
    };
    use serde_json::Value;
    use std::path::Path;

    let font_path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/font_assets/霞鹜文楷.ttf");
    let font_bytes = std::fs::read(&font_path).expect("bundled LXGW WenKai font");
    let fonts = FontBook::new(&font_bytes, &[]).expect("load FontBook");

    let run_pages =
        |text: String, font_size: f32, seed: u64, margin_14mm: bool| -> Vec<Vec<Vec<[f64; 2]>>> {
            let params = if margin_14mm {
                let scale = 1036.0f32 / 1000.0;
                Parameters {
                    width: Some(1036),
                    height: Some(420),
                    font_size: font_size * scale,
                    line_spacing: (font_size * 1.9).round() * scale,
                    left_margin: 98.0,
                    right_margin: 98.0,
                    top_margin: 98.0,
                    bottom_margin: 98.0,
                    layout_style: LayoutStyle::Homework,
                    strikethrough_probability: 0.0,
                    seed,
                    preview: false,
                    ..Parameters::default()
                }
            } else {
                Parameters {
                    width: Some(1000),
                    height: Some(405),
                    font_size,
                    line_spacing: (font_size * 1.9).round(),
                    layout_style: LayoutStyle::Homework,
                    strikethrough_probability: 0.0,
                    seed,
                    preview: false,
                    ..Parameters::default()
                }
            };
            let options = Options {
                width_mm: 148.0,
                pen_mm: 0.35,
                compensation: Compensation::Off,
                mode: Mode::Hybrid,
                dot_dab: false,
                page: None,
            };
            let req = RenderRequest {
                text,
                params,
                fonts: fonts.clone(),
                limits: Limits::default(),
                background: None,
                extra_backgrounds: Vec::new(),
            };
            let book = generate(&req, options, &Cancellation::default(), |_| Ok(())).unwrap();
            let mut buf = Vec::new();
            book.write_plotter_json(&mut buf, &Cancellation::default())
                .unwrap();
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
                        .filter(|s| s["kind"] != "extra")
                        .map(|s| {
                            s["pts"]
                                .as_array()
                                .unwrap()
                                .iter()
                                .map(|p| [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()])
                                .collect::<Vec<_>>()
                        })
                        .filter(|pts| pts.len() >= 2)
                        .collect()
                })
                .collect()
        };

    let raw_box = |sts: &[&Vec<[f64; 2]>]| -> (f64, f64, f64, f64) {
        let (mut l, mut t, mut r, mut b) = (
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        );
        for p in sts.iter().flat_map(|s| s.iter()) {
            l = l.min(p[0]);
            t = t.min(p[1]);
            r = r.max(p[0]);
            b = b.max(p[1]);
        }
        (l, t, r, b)
    };
    let s_box = |s: &[[f64; 2]]| -> (f64, f64, f64, f64) {
        let (mut l, mut t, mut r, mut b) = (
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        );
        for p in s {
            l = l.min(p[0]);
            t = t.min(p[1]);
            r = r.max(p[0]);
            b = b.max(p[1]);
        }
        (l, t, r, b)
    };
    let check_bei_jian_ye_subcell = |slice: &[Vec<[f64; 2]>],
                                     allow_stub: bool|
     -> Option<&'static str> {
        if !(4..=8).contains(&slice.len()) {
            return None;
        }
        let refs: Vec<&Vec<[f64; 2]>> = slice.iter().collect();
        let (cl, ct, cr, cb) = raw_box(&refs);
        let cw = (cr - cl).max(0.0);
        let ch = (cb - ct).max(0.0);
        if cw < 1.4 || ch < 1.8 || ch < 0.50 * cw {
            return None;
        }
        let mut stubs = Vec::new();
        let mut core = Vec::with_capacity(slice.len());
        for s in slice {
            let b = s_box(s);
            if (b.2 - b.0) <= 0.14 * cw && (b.3 - b.1) <= 0.10 * ch {
                stubs.push(b);
            } else {
                core.push((s.as_slice(), b));
            }
        }
        if (!allow_stub && !stubs.is_empty()) || stubs.len() > 1 || !(4..=7).contains(&core.len()) {
            return None;
        }
        if let Some(sb) = stubs.first() {
            let near = core.iter().any(|(_, cb_box)| {
                sb.0 <= cb_box.2 + 0.10 * cw
                    && sb.2 >= cb_box.0 - 0.10 * cw
                    && sb.1 <= cb_box.3 + 0.10 * ch
                    && sb.3 >= cb_box.1 - 0.10 * ch
            });
            if !near {
                return None;
            }
        }
        type StrokeEntry<'a> = (&'a [[f64; 2]], (f64, f64, f64, f64));
        let check_body =
            |body: &[StrokeEntry<'_>], allow_swg: bool| -> Option<(&'static str, bool)> {
                if !(4..=5).contains(&body.len()) {
                    return None;
                }
                let body_refs: Vec<(f64, f64, f64, f64)> = body.iter().map(|(_, b)| *b).collect();
                let (bl, bt, br, bb) = body_refs.iter().fold(
                    (
                        f64::INFINITY,
                        f64::INFINITY,
                        f64::NEG_INFINITY,
                        f64::NEG_INFINITY,
                    ),
                    |a, b| (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3)),
                );
                let bw = (br - bl).max(0.0);
                let bh = (bb - bt).max(0.0);
                if bw < 1.2 || bh < 1.4 || bh < 0.48 * bw {
                    return None;
                }
                let (lv_pts, lv) = body[0];
                let (lp0, lp1) = (lv_pts[0], *lv_pts.last().unwrap());
                let lv_ok = lv.0 <= bl + 0.36 * bw
                    && lv.2 <= bl + 0.42 * bw
                    && (lv.2 - lv.0) <= 0.24 * bw
                    && lv.1 <= bt + 0.14 * bh
                    && (bt + 0.48 * bh..=bt + 0.80 * bh).contains(&lv.3)
                    && (lv.3 - lv.1) >= 0.40 * bh
                    && lp1[1] >= lp0[1] + 0.36 * bh;
                if !lv_ok {
                    return None;
                }
                let (split_wall, rwall_right, rwall_bottom, wall_top, pie_item, tail_item) =
                    if body.len() == 4 {
                        let (hz_pts, hz) = body[1];
                        let (hp0, hp1) = (hz_pts[0], *hz_pts.last().unwrap());
                        let hz_ok = (lv.0 - 0.08 * bw..=lv.2 + 0.14 * bw).contains(&hz.0)
                            && hz.2 >= bl + 0.68 * bw
                            && (hz.2 - hz.0) >= 0.44 * bw
                            && hz.1 <= bt + 0.10 * bh
                            && (bt + 0.44 * bh..=bt + 0.78 * bh).contains(&hz.3)
                            && (hz.3 - hz.1) >= 0.38 * bh
                            && hp0[0] <= hz.0 + 0.18 * bw
                            && hp0[1] <= hz.1 + 0.16 * bh
                            && hp1[0] >= hz.2 - 0.24 * bw
                            && hp1[1] >= hz.3 - 0.16 * bh;
                        if !hz_ok {
                            return None;
                        }
                        (false, hz.2, hz.3, lv.1.min(hz.1), body[2], body[3])
                    } else {
                        let (ktb_pts, ktb) = body[1];
                        let (kp0, kp1) = (ktb_pts[0], *ktb_pts.last().unwrap());
                        let ktb_ok = (lv.0 - 0.06 * bw..=lv.2 + 0.14 * bw).contains(&ktb.0)
                            && ktb.2 >= bl + 0.68 * bw
                            && (ktb.2 - ktb.0) >= 0.42 * bw
                            && (ktb.3 - ktb.1) <= 0.14 * bh
                            && ktb.1 <= bt + 0.10 * bh
                            && kp1[0] >= kp0[0] + 0.36 * bw;
                        let (rv_pts, rv) = body[2];
                        let (rp0, rp1) = (rv_pts[0], *rv_pts.last().unwrap());
                        let rv_ok = rv.0 >= ktb.2 - 0.16 * bw
                            && rv.0 >= bl + 0.64 * bw
                            && (rv.2 - rv.0) <= 0.22 * bw
                            && rv.1 <= ktb.3 + 0.08 * bh
                            && (bt + 0.44 * bh..=bt + 0.78 * bh).contains(&rv.3)
                            && (rv.3 - rv.1) >= 0.36 * bh
                            && rp1[1] >= rp0[1] + 0.32 * bh;
                        if !ktb_ok || !rv_ok {
                            return None;
                        }
                        (
                            true,
                            rv.2.max(ktb.2),
                            rv.3,
                            lv.1.min(ktb.1),
                            body[3],
                            body[4],
                        )
                    };
                let (pie_pts, pie) = pie_item;
                let (pp0, pp1) = (pie_pts[0], *pie_pts.last().unwrap());
                let pie_ok = (lv.0 + 0.10 * bw..=rwall_right - 0.10 * bw).contains(&pp0[0])
                    && pie.1 >= wall_top + 0.03 * bh
                    && pie.1 >= bt + 0.04 * bh
                    && pie.1 <= lv.3 - 0.12 * bh
                    && pie.1 <= rwall_bottom - 0.12 * bh
                    && pie.0 <= bl + 0.16 * bw
                    && pie.0 <= lv.0 + 0.04 * bw
                    && pie.3 >= bb - 0.08 * bh
                    && pie.3 >= lv.3 + 0.16 * bh
                    && (pie.2 - pie.0) >= 0.28 * bw
                    && (pie.3 - pie.1) >= 0.48 * bh
                    && pp0[0] >= pp1[0] + 0.24 * bw
                    && pp1[1] >= pp0[1] + 0.42 * bh;
                if !pie_ok {
                    return None;
                }
                let (tail_pts, tail) = tail_item;
                let (tp0, tp1) = (tail_pts[0], *tail_pts.last().unwrap());
                let is_dot = tail.0 >= bl + 0.46 * bw
                    && tail.0 >= pp1[0] + 0.36 * bw
                    && tail.2 >= br - 0.12 * bw
                    && tail.1 >= pie.1 + 0.22 * bh
                    && tail.1 >= bt + 0.54 * bh
                    && tail.3 >= bb - 0.24 * bh
                    && tail.3 >= rwall_bottom + 0.12 * bh
                    && (0.16 * bw..=0.50 * bw).contains(&(tail.2 - tail.0))
                    && (0.10 * bh..=0.38 * bh).contains(&(tail.3 - tail.1))
                    && tp1[0] >= tp0[0] + 0.12 * bw
                    && tp1[1] >= tp0[1] + 0.08 * bh;
                let is_swg = allow_swg
                    && tail.0 >= bl + 0.42 * bw
                    && tail.2 >= br - 0.06 * bw
                    && tail.1 >= pie.1 + 0.16 * bh
                    && tail.1 >= bt + 0.38 * bh
                    && tail.3 >= bb - 0.22 * bh
                    && tail.3 >= rwall_bottom + 0.16 * bh
                    && (tail.2 - tail.0) >= 0.38 * bw
                    && (tail.3 - tail.1) >= 0.28 * bh
                    && tp0[0] <= tail.0 + 0.12 * bw
                    && tp1[0] >= tail.2 - 0.10 * bw
                    && tail.3 >= tp1[1] + 0.12 * bh;
                if is_dot {
                    Some((if split_wall { "b2" } else { "b1" }, split_wall))
                } else if is_swg {
                    Some((if split_wall { "j2" } else { "j1" }, split_wall))
                } else {
                    None
                }
            };
        if (6..=7).contains(&core.len()) {
            let (tb_pts, tb) = core[0];
            let (tp0, tp1) = (tb_pts[0], *tb_pts.last().unwrap());
            let tb_ok = tb.1 <= ct + 0.05 * ch
                && tb.3 <= ct + 0.14 * ch
                && (tb.3 - tb.1) <= 0.12 * ch
                && tb.0 <= cl + 0.20 * cw
                && tb.2 >= cr - 0.14 * cw
                && (tb.2 - tb.0) >= 0.72 * cw
                && tp1[0] >= tp0[0] + 0.64 * cw;
            let (sp_pts, sp) = core[1];
            let (sp0, sp1) = (sp_pts[0], *sp_pts.last().unwrap());
            let sp_cx = 0.5 * (sp.0 + sp.2);
            let sp_ok = (tb.1 + 0.01 * ch..=tb.3 + 0.06 * ch).contains(&sp.1)
                && (tb.3 + 0.08 * ch..=ct + 0.28 * ch).contains(&sp.3)
                && (0.09 * ch..=0.24 * ch).contains(&(sp.3 - sp.1))
                && (sp.2 - sp.0) <= 0.26 * cw
                && (cl + 0.30 * cw..=cl + 0.64 * cw).contains(&sp_cx)
                && sp1[1] >= sp0[1] + 0.08 * ch
                && sp1[0] <= sp0[0] + 0.03 * cw;
            let body_top = core[2..]
                .iter()
                .map(|(_, b)| b.1)
                .fold(f64::INFINITY, f64::min);
            if !tb_ok || !sp_ok || body_top < tb.3 + 0.05 * ch || sp.3 > body_top + 0.08 * ch {
                return None;
            }
            check_body(&core[2..], false).map(|(_, split)| if split { "ye_y2" } else { "ye_y1" })
        } else if (4..=5).contains(&core.len()) {
            check_body(&core, true).map(|(tag, _)| match tag {
                "b1" => "bei_b1",
                "b2" => "bei_b2",
                "j1" => "jian_j1",
                _ => "jian_j2",
            })
        } else {
            None
        }
    };

    let targets: Vec<char> =
        "贝财账败贤货质贫购贪见观规视览觉页顶项顺须领颗题颜额目日口田由甲申四皿且具直真县同周冈网用内肉向风凤凡几月丹册央久欠只兄兑克儿元先光"
            .chars()
            .collect();
    let batch_text = targets
        .iter()
        .map(char::to_string)
        .collect::<Vec<_>>()
        .join("\n---\n");

    let p64 = run_pages(batch_text.clone(), 64.0, 7, false);
    let by64 = |c: char| &p64[targets.iter().position(|&x| x == c).unwrap()];
    assert_eq!(
        check_bei_jian_ye_subcell(&by64('贝')[0..4], false),
        Some("bei_b1"),
        "贝 (64px) bei_b1"
    );
    assert_eq!(
        check_bei_jian_ye_subcell(&by64('顺')[3..9], false),
        Some("ye_y1"),
        "顺 (64px) ye_y1"
    );

    let p80 = run_pages(batch_text.clone(), 80.0, 7, false);
    let by80 = |c: char| &p80[targets.iter().position(|&x| x == c).unwrap()];
    assert_eq!(
        check_bei_jian_ye_subcell(&by80('贫')[4..8], false),
        Some("bei_b1"),
        "贫 (80px) bei_b1"
    );
    assert_eq!(
        check_bei_jian_ye_subcell(&by80('页')[0..6], false),
        Some("ye_y1"),
        "页 (80px) ye_y1"
    );
    assert_eq!(
        check_bei_jian_ye_subcell(&by80('项')[3..9], false),
        Some("ye_y1"),
        "项 (80px) ye_y1"
    );
    assert_eq!(
        check_bei_jian_ye_subcell(&by80('顺')[3..9], false),
        Some("ye_y1"),
        "顺 (80px) ye_y1"
    );
    assert_eq!(
        check_bei_jian_ye_subcell(&by80('须')[3..9], false),
        Some("ye_y1"),
        "须 (80px) ye_y1"
    );

    let p64m = run_pages(batch_text.clone(), 64.0, 7, true);
    let by64m = |c: char| &p64m[targets.iter().position(|&x| x == c).unwrap()];
    assert_eq!(
        check_bei_jian_ye_subcell(&by64m('贝')[0..4], false),
        Some("bei_b1"),
        "贝 (64px, m14) bei_b1"
    );
    assert_eq!(
        check_bei_jian_ye_subcell(&by64m('项')[3..9], false),
        Some("ye_y1"),
        "项 (64px, m14) ye_y1"
    );
    assert_eq!(
        check_bei_jian_ye_subcell(&by64m('须')[3..9], false),
        Some("ye_y1"),
        "须 (64px, m14) ye_y1"
    );

    let p80m = run_pages(batch_text, 80.0, 7, true);
    let by80m = |c: char| &p80m[targets.iter().position(|&x| x == c).unwrap()];
    assert_eq!(
        check_bei_jian_ye_subcell(&by80m('贝')[0..4], false),
        Some("bei_b1"),
        "贝 (80px, m14) bei_b1"
    );

    let negs: Vec<char> =
        "目日口田由甲申四皿且具直真县同周冈网用内肉向风凤凡几月丹册央久欠只兄兑克儿元先光"
            .chars()
            .collect();
    for (label, pages) in [
        ("64px", &p64),
        ("80px", &p80),
        ("64px, m14", &p64m),
        ("80px, m14", &p80m),
    ] {
        for neg in &negs {
            let st = &pages[targets.iter().position(|x| x == neg).unwrap()];
            for win_len in 4..=8 {
                for w in st.windows(win_len) {
                    assert!(
                        check_bei_jian_ye_subcell(w, true).is_none(),
                        "{neg} ({label}) negative window(len={win_len}) matched Rule 0a-14"
                    );
                }
            }
        }
    }
}

#[test]
fn rule_0a15_che_compounds_real_font_order() {
    use handwriting_core::writerstudio::{Compensation, Mode, Options, generate};
    use handwriting_core::{
        Cancellation, FontBook, LayoutStyle, Limits, Parameters, RenderRequest,
    };
    use serde_json::Value;
    use std::path::Path;

    let font_path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/font_assets/霞鹜文楷.ttf");
    let font_bytes = std::fs::read(&font_path).expect("bundled LXGW WenKai font");
    let fonts = FontBook::new(&font_bytes, &[]).expect("load FontBook");

    let run_pages =
        |text: String, font_size: f32, seed: u64, margin_14mm: bool| -> Vec<Vec<Vec<[f64; 2]>>> {
            let params = if margin_14mm {
                let scale = 1036.0f32 / 1000.0;
                Parameters {
                    width: Some(1036),
                    height: Some(420),
                    font_size: font_size * scale,
                    line_spacing: (font_size * 1.9).round() * scale,
                    left_margin: 98.0,
                    right_margin: 98.0,
                    top_margin: 98.0,
                    bottom_margin: 98.0,
                    layout_style: LayoutStyle::Homework,
                    strikethrough_probability: 0.0,
                    seed,
                    preview: false,
                    ..Parameters::default()
                }
            } else {
                Parameters {
                    width: Some(1000),
                    height: Some(405),
                    font_size,
                    line_spacing: (font_size * 1.9).round(),
                    layout_style: LayoutStyle::Homework,
                    strikethrough_probability: 0.0,
                    seed,
                    preview: false,
                    ..Parameters::default()
                }
            };
            let options = Options {
                width_mm: 148.0,
                pen_mm: 0.35,
                compensation: Compensation::Off,
                mode: Mode::Hybrid,
                dot_dab: false,
                page: None,
            };
            let req = RenderRequest {
                text,
                params,
                fonts: fonts.clone(),
                limits: Limits::default(),
                background: None,
                extra_backgrounds: Vec::new(),
            };
            let book = generate(&req, options, &Cancellation::default(), |_| Ok(())).unwrap();
            let mut buf = Vec::new();
            book.write_plotter_json(&mut buf, &Cancellation::default())
                .unwrap();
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
                        .filter(|s| s["kind"] != "extra")
                        .map(|s| {
                            s["pts"]
                                .as_array()
                                .unwrap()
                                .iter()
                                .map(|p| [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()])
                                .collect::<Vec<_>>()
                        })
                        .filter(|pts| pts.len() >= 2)
                        .collect()
                })
                .collect()
        };

    type StrokeBox = (f64, f64, f64, f64);
    type StrokeEntry<'a> = (&'a [[f64; 2]], StrokeBox);

    let s_box = |s: &[[f64; 2]]| -> StrokeBox {
        let (mut l, mut t, mut r, mut b) = (
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        );
        for p in s {
            l = l.min(p[0]);
            t = t.min(p[1]);
            r = r.max(p[0]);
            b = b.max(p[1]);
        }
        (l, t, r, b)
    };
    let check_che_subcell = |slice: &[Vec<[f64; 2]>], allow_stub: bool| -> Option<&'static str> {
        if !(4..=8).contains(&slice.len()) {
            return None;
        }
        let entries: Vec<StrokeEntry<'_>> =
            slice.iter().map(|s| (s.as_slice(), s_box(s))).collect();
        let (cl, ct, cr, cb) = entries.iter().fold(
            (
                f64::INFINITY,
                f64::INFINITY,
                f64::NEG_INFINITY,
                f64::NEG_INFINITY,
            ),
            |a, (_, b)| (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3)),
        );
        let cw = (cr - cl).max(0.0);
        let ch = (cb - ct).max(0.0);
        if cw < 1.4 || ch < 1.8 || ch < 0.48 * cw {
            return None;
        }
        let mut stubs = Vec::new();
        let mut core: Vec<StrokeEntry<'_>> = Vec::with_capacity(slice.len());
        for (pts, b) in entries {
            if (b.2 - b.0) <= 0.14 * cw && (b.3 - b.1) <= 0.08 * ch {
                stubs.push(b);
            } else {
                core.push((pts, b));
            }
        }
        if (!allow_stub && !stubs.is_empty()) || stubs.len() > 1 || !(4..=7).contains(&core.len()) {
            return None;
        }
        if let Some(sb) = stubs.first() {
            let near = core.iter().any(|(_, cb_box)| {
                sb.0 <= cb_box.2 + 0.10 * cw
                    && sb.2 >= cb_box.0 - 0.10 * cw
                    && sb.1 <= cb_box.3 + 0.10 * ch
                    && sb.3 >= cb_box.1 - 0.10 * ch
            });
            if !near {
                return None;
            }
        }
        let is_intact_ub = |(pts, b): StrokeEntry<'_>| {
            let (p0, p1) = (pts[0], *pts.last().unwrap());
            b.0 <= cl + 0.24 * cw
                && b.2 >= cl + 0.70 * cw
                && (b.2 - b.0) >= 0.55 * cw
                && b.1 <= ct + 0.26 * ch
                && b.3 <= ct + 0.30 * ch
                && (b.3 - b.1) <= 0.16 * ch
                && p1[0] >= p0[0] + 0.48 * cw
        };
        let is_ub_l = |(pts, b): StrokeEntry<'_>| {
            let (p0, p1) = (pts[0], *pts.last().unwrap());
            b.0 <= cl + 0.20 * cw
                && (cl + 0.28 * cw..=cl + 0.52 * cw).contains(&b.2)
                && (b.2 - b.0) >= 0.18 * cw
                && (b.3 - b.1) <= 0.10 * ch
                && b.1 <= ct + 0.26 * ch
                && b.3 <= ct + 0.30 * ch
                && p1[0] >= p0[0] + 0.14 * cw
        };
        let (mut idx, ub_top, ub_bot) = if is_intact_ub(core[0]) {
            let b = core[0].1;
            (1usize, b.1, b.3)
        } else if core.len() >= 2 && is_ub_l(core[0]) {
            let ul = core[0].1;
            let (rp, ur) = core[1];
            let (rp0, rp1) = (rp[0], *rp.last().unwrap());
            let ul_cy = 0.5 * (ul.1 + ul.3);
            let ur_cy = 0.5 * (ur.1 + ur.3);
            if !((ul.2 + 0.01 * cw..=ul.2 + 0.18 * cw).contains(&ur.0)
                && ur.2 >= cl + 0.78 * cw
                && (ur.2 - ur.0) >= 0.34 * cw
                && (ur.3 - ur.1) <= 0.11 * ch
                && ur.1 <= ct + 0.24 * ch
                && ur.3 <= ct + 0.28 * ch
                && (ur_cy - ul_cy).abs() <= 0.09 * ch
                && rp1[0] >= rp0[0] + 0.30 * cw
                && (ur.2 - ul.0) >= 0.72 * cw)
            {
                return None;
            }
            (2usize, ul.1.min(ur.1), ul.3.max(ur.3))
        } else {
            return None;
        };
        if idx >= core.len() {
            return None;
        }
        // Optional severed `pz_top`.
        let has_pz_top = {
            let (tp, tb) = core[idx];
            let (tp0, tp1) = (tp[0], *tp.last().unwrap());
            let cx = 0.5 * (tb.0 + tb.2);
            tb.1 <= ct + 0.04 * ch
                && (ub_top - 0.04 * ch..=ub_bot + 0.04 * ch).contains(&tb.3)
                && (0.08 * ch..=0.22 * ch).contains(&(tb.3 - tb.1))
                && (tb.2 - tb.0) <= 0.14 * cw
                && (cl + 0.30 * cw..=cl + 0.56 * cw).contains(&cx)
                && tp1[1] >= tp0[1] + 0.07 * ch
        };
        if has_pz_top {
            idx += 1;
        }
        if idx >= core.len() {
            return None;
        }
        let max_pz_top = if has_pz_top {
            ub_bot + 0.08 * ch
        } else {
            ct + 0.18 * ch
        };
        let pz_bot = {
            let (pp, pb) = core[idx];
            let (pp0, pp1) = (pp[0], *pp.last().unwrap());
            let is_pz1 = pb.1 <= max_pz_top
                && (ct + 0.40 * ch..=ct + 0.60 * ch).contains(&pb.3)
                && (cl + 0.10 * cw..=cl + 0.34 * cw).contains(&pb.0)
                && pb.2 >= cl + 0.70 * cw
                && (pb.2 - pb.0) >= 0.50 * cw
                && (pb.3 - pb.1) >= if has_pz_top { 0.26 * ch } else { 0.32 * ch }
                && pp0[0] >= pb.0 + 0.07 * cw
                && pp0[1] <= pb.1 + 0.08 * ch
                && pp1[0] >= pb.2 - 0.12 * cw
                && pp1[1] >= pp0[1] + 0.20 * ch;
            if is_pz1 {
                idx += 1;
                pb.3
            } else if idx + 1 < core.len() {
                let pie_ok = pb.1 <= max_pz_top
                    && (ct + 0.38 * ch..=ct + 0.65 * ch).contains(&pb.3)
                    && (cl + 0.08 * cw..=cl + 0.32 * cw).contains(&pb.0)
                    && pb.2 <= cl + 0.66 * cw
                    && (0.08 * cw..=0.52 * cw).contains(&(pb.2 - pb.0))
                    && (pb.3 - pb.1) >= if has_pz_top { 0.22 * ch } else { 0.30 * ch }
                    && pp0[0] >= pp1[0] + 0.08 * cw
                    && pp1[1] >= pp0[1] + if has_pz_top { 0.20 * ch } else { 0.28 * ch };
                let (bp, bb) = core[idx + 1];
                let (bp0, bp1) = (bp[0], *bp.last().unwrap());
                let bar_ok = (pb.0 - 0.06 * cw..=pb.0 + 0.16 * cw).contains(&bb.0)
                    && bb.2 >= cl + 0.72 * cw
                    && (bb.2 - bb.0) >= 0.46 * cw
                    && (bb.3 - bb.1) <= 0.16 * ch
                    && (pb.3 - 0.15 * ch..=pb.3 + 0.04 * ch).contains(&bb.1)
                    && (pb.3 - 0.08 * ch..=pb.3 + 0.08 * ch).contains(&bb.3)
                    && (bp1[0] - bp0[0]).abs() >= 0.42 * cw;
                if !pie_ok || !bar_ok {
                    return None;
                }
                idx += 2;
                pb.3.max(bb.3)
            } else {
                return None;
            }
        };
        let rest = &core[idx..];
        if !(2..=3).contains(&rest.len()) {
            return None;
        }
        let check_stem = |items: &[StrokeEntry<'_>]| -> Option<(f64, f64, f64)> {
            match items.len() {
                1 => {
                    let (sp, sb) = items[0];
                    let (sp0, sp1) = (sp[0], *sp.last().unwrap());
                    let cx = 0.5 * (sb.0 + sb.2);
                    ((sb.2 - sb.0) <= 0.28 * cw
                        && (cl + 0.34 * cw..=cl + 0.72 * cw).contains(&cx)
                        && (ub_top + 0.02 * ch..=pz_bot - 0.06 * ch).contains(&sb.1)
                        && sb.3 >= cb - 0.06 * ch
                        && (sb.3 - sb.1) >= 0.60 * ch
                        && sp1[1] >= sp0[1] + 0.54 * ch)
                        .then_some((sb.0, sb.2, sb.3))
                }
                2 => {
                    let (up, ub) = items[0];
                    let (up0, up1) = (up[0], *up.last().unwrap());
                    let (lp, lb) = items[1];
                    let (lp0, lp1) = (lp[0], *lp.last().unwrap());
                    let ucx = 0.5 * (ub.0 + ub.2);
                    let lcx = 0.5 * (lb.0 + lb.2);
                    ((ub.2 - ub.0) <= 0.30 * cw
                        && (cl + 0.36 * cw..=cl + 0.72 * cw).contains(&ucx)
                        && (ub_top + 0.02 * ch..=pz_bot - 0.06 * ch).contains(&ub.1)
                        && (ct + 0.62 * ch..=ct + 0.86 * ch).contains(&ub.3)
                        && (ub.3 - ub.1) >= 0.28 * ch
                        && up1[1] >= up0[1] + 0.24 * ch
                        && (lb.2 - lb.0) <= 0.24 * cw
                        && (lcx - ucx).abs() <= 0.12 * cw
                        && (ub.3..=ub.3 + 0.14 * ch).contains(&lb.1)
                        && lb.3 >= cb - 0.06 * ch
                        && (lb.3 - lb.1) >= 0.10 * ch
                        && lp1[1] >= lp0[1] + 0.08 * ch)
                        .then_some((ub.0.min(lb.0), ub.2.max(lb.2), ub.3.max(lb.3)))
                }
                _ => None,
            }
        };
        let check_cross =
            |items: &[StrokeEntry<'_>], st_l: f64, st_r: f64, st_b: f64| -> Option<(f64, bool)> {
                match items.len() {
                    1 => {
                        let (cp, cbx) = items[0];
                        let (cp0, cp1) = (cp[0], *cp.last().unwrap());
                        if !(cbx.0 <= cl + 0.14 * cw
                            && cbx.2 >= cl + 0.80 * cw
                            && (cbx.2 - cbx.0) >= 0.74 * cw
                            && cbx.1 >= pz_bot + 0.04 * ch
                            && cbx.3 <= st_b - 0.03 * ch
                            && (cbx.3 - cbx.1) <= 0.28 * ch
                            && (cp1[0] - cp0[0]).abs() >= 0.66 * cw)
                        {
                            return None;
                        }
                        let (yl, yr) = if cp1[0] >= cp0[0] {
                            (cp0[1], cp1[1])
                        } else {
                            (cp1[1], cp0[1])
                        };
                        Some(((yl - yr) / (cbx.2 - cbx.0).max(1e-6), false))
                    }
                    2 => {
                        let (p0, b0) = items[0];
                        let (p1, b1) = items[1];
                        if !(b0.0 <= cl + 0.10 * cw
                            && (st_l - 0.08 * cw..=st_r + 0.06 * cw).contains(&b0.2)
                            && (st_l - 0.02 * cw..=st_r + 0.16 * cw).contains(&b1.0)
                            && b1.2 >= cl + 0.84 * cw
                            && (b1.2 - b0.0) >= 0.82 * cw
                            && b0.1 >= pz_bot + 0.06 * ch
                            && b1.1 >= pz_bot + 0.04 * ch
                            && b0.3 <= st_b - 0.04 * ch
                            && b1.3 <= st_b - 0.08 * ch
                            && (b0.3 - b0.1) <= 0.16 * ch
                            && (b1.3 - b1.1) <= 0.16 * ch
                            && b0.1 >= b1.1 + 0.03 * ch)
                        {
                            return None;
                        }
                        let yl = if p0.last().unwrap()[0] >= p0[0][0] {
                            p0[0][1]
                        } else {
                            p0.last().unwrap()[1]
                        };
                        let yr = if p1.last().unwrap()[0] >= p1[0][0] {
                            p1.last().unwrap()[1]
                        } else {
                            p1[0][1]
                        };
                        Some(((yl - yr) / (b1.2 - b0.0).max(1e-6), true))
                    }
                    _ => None,
                }
            };

        // Branch B (`che_radical`): `stem_seq -> cross_seq`.
        for stem_len in 1..rest.len() {
            if let Some((sl, sr, sb)) = check_stem(&rest[..stem_len])
                && let Some((slope, split_ti)) = check_cross(&rest[stem_len..], sl, sr, sb)
                && (split_ti
                    || (ch >= 1.58 * cw && slope >= 0.12)
                    || (ch >= 1.28 * cw && slope >= 0.20))
            {
                return Some("che_radical");
            }
        }
        // Branch A (`che_full`): `cross_seq -> stem_seq`.
        for cross_len in 1..rest.len() {
            if let Some((sl, sr, sb)) = check_stem(&rest[cross_len..])
                && let Some((slope, split_ti)) = check_cross(&rest[..cross_len], sl, sr, sb)
                && !split_ti
                && !(ch >= 1.58 * cw && slope >= 0.12)
                && !(ch >= 1.28 * cw && slope >= 0.20)
            {
                return Some("che_full");
            }
        }
        None
    };

    let targets: Vec<char> =
        "车轨转轮轻较软输载轴辅辈辉库军连辆辑辖轰暂斩东乐练牛生午年丰王土士干于开井羊美半平手毛失矢朱未末本木禾中申由甲田虫母舟特物牧衣表长马书专传云去至室牙"
            .chars()
            .collect();
    let batch_text = targets
        .iter()
        .map(char::to_string)
        .collect::<Vec<_>>()
        .join("\n---\n");

    let p64 = run_pages(batch_text.clone(), 64.0, 7, false);
    let by64 = |c: char| &p64[targets.iter().position(|&x| x == c).unwrap()];
    for (c, range, allow_stub, expected) in [
        ('车', 0..6, false, "che_full"),
        ('转', 0..4, false, "che_radical"),
        ('轮', 0..5, false, "che_radical"),
        ('轻', 0..5, false, "che_radical"),
        ('轴', 0..4, false, "che_radical"),
        ('辅', 0..6, false, "che_radical"),
        ('军', 3..9, false, "che_full"),
        ('辆', 0..5, false, "che_radical"),
        ('辑', 0..5, false, "che_radical"),
    ] {
        assert_eq!(
            check_che_subcell(&by64(c)[range.clone()], allow_stub),
            Some(expected),
            "{c} (64px) {range:?}"
        );
    }

    let p80 = run_pages(batch_text.clone(), 80.0, 7, false);
    let by80 = |c: char| &p80[targets.iter().position(|&x| x == c).unwrap()];
    for (c, range, allow_stub, expected) in [
        ('轮', 0..7, true, "che_radical"),
        ('轻', 0..6, false, "che_radical"),
        ('较', 0..7, false, "che_radical"),
        ('软', 0..6, false, "che_radical"),
        ('轴', 0..6, false, "che_radical"),
        ('辅', 0..7, false, "che_radical"),
        ('库', 3..8, false, "che_full"),
        ('暂', 0..6, false, "che_radical"),
    ] {
        assert_eq!(
            check_che_subcell(&by80(c)[range.clone()], allow_stub),
            Some(expected),
            "{c} (80px) {range:?}"
        );
    }

    let p64m = run_pages(batch_text.clone(), 64.0, 7, true);
    let by64m = |c: char| &p64m[targets.iter().position(|&x| x == c).unwrap()];
    for (c, range, allow_stub, expected) in [
        ('轮', 0..5, false, "che_radical"),
        ('轻', 0..4, false, "che_radical"),
        ('软', 0..4, false, "che_radical"),
        ('辉', 8..13, false, "che_full"),
        ('库', 3..9, false, "che_full"),
        ('斩', 0..6, false, "che_radical"),
    ] {
        assert_eq!(
            check_che_subcell(&by64m(c)[range.clone()], allow_stub),
            Some(expected),
            "{c} (64px, m14) {range:?}"
        );
    }

    let p80m = run_pages(batch_text, 80.0, 7, true);
    let by80m = |c: char| &p80m[targets.iter().position(|&x| x == c).unwrap()];
    for (c, range, allow_stub, expected) in [
        ('转', 0..5, false, "che_radical"),
        ('轮', 0..6, false, "che_radical"),
        ('轻', 0..6, true, "che_radical"),
        ('较', 0..6, false, "che_radical"),
        ('软', 0..5, false, "che_radical"),
        ('轴', 0..7, false, "che_radical"),
        ('库', 3..8, false, "che_full"),
        ('暂', 0..7, false, "che_radical"),
    ] {
        assert_eq!(
            check_che_subcell(&by80m(c)[range.clone()], allow_stub),
            Some(expected),
            "{c} (80px, m14) {range:?}"
        );
    }

    let negs: Vec<char> =
        "东乐练牛生午年丰王土士干于开井羊美半平手毛失矢朱未末本木禾中申由甲田虫母舟特物牧衣表长马书专传云去至室牙"
            .chars()
            .collect();
    for (label, pages) in [
        ("64px", &p64),
        ("80px", &p80),
        ("64px, m14", &p64m),
        ("80px, m14", &p80m),
    ] {
        for neg in &negs {
            let st = &pages[targets.iter().position(|x| x == neg).unwrap()];
            for win_len in 4..=8 {
                for w in st.windows(win_len) {
                    assert!(
                        check_che_subcell(w, true).is_none(),
                        "{neg} ({label}) negative window(len={win_len}) matched Rule 0a-15"
                    );
                }
            }
        }
    }
}

#[test]
fn rule_0a16_shi_and_yi_compounds_real_font_order() {
    use handwriting_core::writerstudio::{Compensation, Mode, Options, generate};
    use handwriting_core::{
        Cancellation, FontBook, LayoutStyle, Limits, Parameters, RenderRequest,
    };
    use serde_json::Value;
    use std::path::Path;

    let font_path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/font_assets/霞鹜文楷.ttf");
    let font_bytes = std::fs::read(&font_path).expect("bundled LXGW WenKai font");
    let fonts = FontBook::new(&font_bytes, &[]).expect("load FontBook");

    let run_pages =
        |text: String, font_size: f32, seed: u64, margin_14mm: bool| -> Vec<Vec<Vec<[f64; 2]>>> {
            let params = if margin_14mm {
                let scale = 1036.0f32 / 1000.0;
                Parameters {
                    width: Some(1036),
                    height: Some(420),
                    font_size: font_size * scale,
                    line_spacing: (font_size * 1.9).round() * scale,
                    left_margin: 98.0,
                    right_margin: 98.0,
                    top_margin: 98.0,
                    bottom_margin: 98.0,
                    layout_style: LayoutStyle::Homework,
                    strikethrough_probability: 0.0,
                    seed,
                    preview: false,
                    ..Parameters::default()
                }
            } else {
                Parameters {
                    width: Some(1000),
                    height: Some(405),
                    font_size,
                    line_spacing: (font_size * 1.9).round(),
                    layout_style: LayoutStyle::Homework,
                    strikethrough_probability: 0.0,
                    seed,
                    preview: false,
                    ..Parameters::default()
                }
            };
            let options = Options {
                width_mm: 148.0,
                pen_mm: 0.35,
                compensation: Compensation::Off,
                mode: Mode::Hybrid,
                dot_dab: false,
                page: None,
            };
            let req = RenderRequest {
                text,
                params,
                fonts: fonts.clone(),
                limits: Limits::default(),
                background: None,
                extra_backgrounds: Vec::new(),
            };
            let book = generate(&req, options, &Cancellation::default(), |_| Ok(())).unwrap();
            let mut buf = Vec::new();
            book.write_plotter_json(&mut buf, &Cancellation::default())
                .unwrap();
            let json: Value = serde_json::from_slice(&buf).unwrap();
            json["pages"]
                .as_array()
                .unwrap()
                .iter()
                .map(|pg| {
                    let mut out = Vec::new();
                    for blk in pg["blocks"].as_array().unwrap() {
                        for st in blk["strokes"].as_array().unwrap() {
                            if st["kind"].as_str() == Some("extra") {
                                continue;
                            }
                            let pts: Vec<[f64; 2]> = st["pts"]
                                .as_array()
                                .unwrap()
                                .iter()
                                .map(|p| [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()])
                                .collect();
                            if pts.len() >= 2 {
                                out.push(pts);
                            }
                        }
                    }
                    out
                })
                .collect()
        };

    type StrokeEntry<'a> = (&'a [[f64; 2]], (f64, f64, f64, f64));
    let bbox = |pts: &[[f64; 2]]| -> (f64, f64, f64, f64) {
        let mut l = f64::INFINITY;
        let mut t = f64::INFINITY;
        let mut r = f64::NEG_INFINITY;
        let mut b = f64::NEG_INFINITY;
        for p in pts {
            l = l.min(p[0]);
            t = t.min(p[1]);
            r = r.max(p[0]);
            b = b.max(p[1]);
        }
        (l, t, r, b)
    };

    // Mirrors `Rule 0a-16` canonical order verification on normalized plotter-json strokes.
    let check_shi_yi_subcell = |sub: &[Vec<[f64; 2]>], allow_stub: bool| -> Option<&'static str> {
        if !(3..=7).contains(&sub.len()) {
            return None;
        }
        // Mirror `route::groups()` exact 0.205 mm endpoint chaining without altering `BatchBox`es.
        let n_sub = sub.len();
        let mut parents: Vec<usize> = (0..n_sub).collect();
        let find = |parents: &mut [usize], mut i: usize| -> usize {
            while parents[i] != i {
                parents[i] = parents[parents[i]];
                i = parents[i];
            }
            i
        };
        for i in 0..n_sub {
            let ei = [sub[i][0], *sub[i].last().unwrap()];
            for (j, sj) in sub.iter().enumerate().skip(i + 1) {
                let ej = [sj[0], *sj.last().unwrap()];
                let connected = ei
                    .iter()
                    .any(|a| ej.iter().any(|b| (a[0] - b[0]).hypot(a[1] - b[1]) <= 0.205));
                if connected {
                    let p = find(&mut parents, i);
                    let q = find(&mut parents, j);
                    parents[p.max(q)] = p.min(q);
                }
            }
        }
        let mut grouped: Vec<Vec<[f64; 2]>> = vec![Vec::new(); n_sub];
        for (i, s) in sub.iter().enumerate() {
            let r = find(&mut parents, i);
            grouped[r].extend_from_slice(s);
        }
        grouped.retain(|g| !g.is_empty());
        if !(3..=7).contains(&grouped.len()) {
            return None;
        }
        let entries: Vec<StrokeEntry<'_>> =
            grouped.iter().map(|s| (s.as_slice(), bbox(s))).collect();
        let cl = entries.iter().map(|e| e.1.0).fold(f64::INFINITY, f64::min);
        let ct = entries.iter().map(|e| e.1.1).fold(f64::INFINITY, f64::min);
        let cr = entries
            .iter()
            .map(|e| e.1.2)
            .fold(f64::NEG_INFINITY, f64::max);
        let cb = entries
            .iter()
            .map(|e| e.1.3)
            .fold(f64::NEG_INFINITY, f64::max);
        let cw = cr - cl;
        let ch = cb - ct;
        if cw < 1.4 || ch < 2.5 || ch < 1.68 * cw {
            return None;
        }
        let mut stubs: Vec<(StrokeEntry<'_>, usize)> = Vec::new();
        let mut core: Vec<StrokeEntry<'_>> = Vec::new();
        for (idx, e) in entries.into_iter().enumerate() {
            let (w, h) = (e.1.2 - e.1.0, e.1.3 - e.1.1);
            if w <= 0.14 * cw && h <= 0.08 * ch {
                stubs.push((e, idx));
            } else {
                core.push(e);
            }
        }
        if stubs.len() > 1 || (!allow_stub && !stubs.is_empty()) || !(3..=6).contains(&core.len()) {
            return None;
        }
        if let Some((sb, st_idx)) = stubs.first().copied() {
            let near = core.iter().any(|cb| {
                sb.1.0 <= cb.1.2 + 0.10 * cw
                    && sb.1.2 >= cb.1.0 - 0.10 * cw
                    && sb.1.1 <= cb.1.3 + 0.10 * ch
                    && sb.1.3 >= cb.1.1 - 0.10 * ch
            });
            if !near {
                return None;
            }
            let (sx, sy) = (0.5 * (sb.1.0 + sb.1.2), 0.5 * (sb.1.1 + sb.1.3));
            let best_pos = core
                .iter()
                .enumerate()
                .min_by(|(_, a), (_, b)| {
                    let dist2 = |cb: &StrokeEntry<'_>| {
                        let px = sx.clamp(cb.1.0, cb.1.2);
                        let py = sy.clamp(cb.1.1, cb.1.3);
                        (sx - px).powi(2) + (sy - py).powi(2)
                    };
                    dist2(a).total_cmp(&dist2(b))
                })
                .map(|(i, _)| i)
                .unwrap();
            if st_idx != best_pos + 1 {
                return None;
            }
        }
        let nbox = |e: StrokeEntry<'_>| {
            (
                (e.1.0 - cl) / cw,
                (e.1.1 - ct) / ch,
                (e.1.2 - cl) / cw,
                (e.1.3 - ct) / ch,
            )
        };
        let np0 = |e: StrokeEntry<'_>| [(e.0[0][0] - cl) / cw, (e.0[0][1] - ct) / ch];
        let np1 = |e: StrokeEntry<'_>| {
            let last = *e.0.last().unwrap();
            [(last[0] - cl) / cw, (last[1] - ct) / ch]
        };
        let max_nx = |e: StrokeEntry<'_>| {
            e.0.iter()
                .map(|p| ((p[0] - cl) / cw, (p[1] - ct) / ch))
                .max_by(|a, b| a.0.total_cmp(&b.0))
                .unwrap()
        };
        let min_ny = |e: StrokeEntry<'_>| {
            e.0.iter()
                .map(|p| ((p[0] - cl) / cw, (p[1] - ct) / ch))
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .unwrap()
        };
        let is_right_dot = |e: StrokeEntry<'_>, sx: f64, bb: f64| {
            let (l, t, r, b) = nbox(e);
            let (p0, p1) = (np0(e), np1(e));
            l >= 0.44f64.max(sx - 0.06)
                && r >= 0.74
                && (0.40f64.max(bb + 0.10)..=0.66).contains(&t)
                && (0.50..=0.78).contains(&b)
                && (0.12..=0.58).contains(&(r - l))
                && (0.03..=0.22).contains(&(b - t))
                && p1[0] >= p0[0] + 0.10
                && p1[1] >= p0[1] + 0.02
        };
        let is_short_pie = |e: StrokeEntry<'_>, sx: f64, bb: f64| {
            let (l, t, r, b) = nbox(e);
            let (p0, p1) = (np0(e), np1(e));
            l >= 0.46f64.max(sx - 0.08)
                && r >= 0.74
                && (0.28f64.max(bb + 0.02)..=0.56).contains(&t)
                && (0.44..=0.70).contains(&b)
                && (0.10..=0.46).contains(&(r - l))
                && (0.08..=0.28).contains(&(b - t))
                && p0[0] >= p1[0] + 0.02
                && p1[1] >= p0[1] + 0.07
        };
        let is_fw = |e: StrokeEntry<'_>, sx: f64, bb: f64| {
            let (l, t, r, b) = nbox(e);
            let (p0, p1) = (np0(e), np1(e));
            let (ax, ay) = min_ny(e);
            l <= 0.06
                && r >= 0.90
                && (r - l) >= 0.86
                && (0.46f64.max(bb + 0.14)..=0.62).contains(&t)
                && (0.68..=0.82).contains(&b)
                && (0.12..=0.26).contains(&(b - t))
                && (p1[0] - p0[0]).abs() >= 0.86
                && p0[1] >= ay + 0.05
                && p1[1] >= ay + 0.05
                && (ax - sx).abs() <= 0.22
        };
        let check_tail = |rem: &[StrokeEntry<'_>], sx: f64, bb: f64| -> Option<&'static str> {
            match *rem {
                [r0] if is_right_dot(r0, sx, bb) => Some("shi"),
                [a, b]
                    if is_short_pie(a, sx, bb)
                        && is_right_dot(b, sx, bb)
                        && nbox(a).1 <= nbox(b).1 + 0.04 =>
                {
                    Some("yi")
                }
                _ => None,
            }
        };
        let check_fw_tail = |rem: &[StrokeEntry<'_>], sx: f64, bb: f64| -> Option<&'static str> {
            match *rem {
                [fw] if is_fw(fw, sx, bb) => Some("shi_fw"),
                [fw, sp] if is_fw(fw, sx, bb) && is_short_pie(sp, sx, bb) => Some("yi_fw"),
                _ => None,
            }
        };
        let is_top_bar = |e: StrokeEntry<'_>, max_top: f64| {
            let (l, t, r, b) = nbox(e);
            let (p0, p1) = (np0(e), np1(e));
            l <= 0.28
                && r >= 0.52
                && (r - l) >= 0.42
                && (b - t) <= 0.12
                && (0.04..=max_top).contains(&t)
                && b <= max_top + 0.06
                && p1[0] >= p0[0] + 0.36
                && (p1[1] - p0[1]).abs() <= 0.08
        };
        let is_low_stem = |e: StrokeEntry<'_>, min_top: f64| {
            let (l, t, r, b) = nbox(e);
            let (p0, p1) = (np0(e), np1(e));
            let cx = 0.5 * (l + r);
            (r - l) <= 0.24
                && (0.36..=0.78).contains(&cx)
                && (min_top..=0.66).contains(&t)
                && b >= 0.94
                && (b - t) >= 0.34
                && p1[1] >= p0[1] + 0.30
        };
        let is_low_pie = |e: StrokeEntry<'_>, bb: f64| {
            let (l, t, r, b) = nbox(e);
            let (p0, p1) = (np0(e), np1(e));
            let diag = (p0[0] >= p1[0] + 0.34 && p1[1] >= p0[1] + 0.10)
                || (p1[0] >= p0[0] + 0.34 && p0[1] >= p1[1] + 0.08);
            l <= 0.15
                && (0.44..=1.00).contains(&r)
                && (r - l) >= 0.40
                && (0.22f64.max(bb - 0.03)..=0.63).contains(&t)
                && (0.62..=0.85).contains(&b)
                && (0.12..=0.54).contains(&(b - t))
                && diag
        };
        let is_top_dot = |e: StrokeEntry<'_>| {
            let (l, t, r, b) = nbox(e);
            let (p0, p1) = (np0(e), np1(e));
            t <= 0.05
                && b <= 0.27
                && (0.06..=0.26).contains(&(b - t))
                && (0.14..=0.62).contains(&(r - l))
                && l >= 0.10
                && r >= 0.28
                && p1[0] >= p0[0] + 0.12
                && p1[1] >= p0[1] + 0.06
        };

        // Family A checks (canonical order: core[0] == top_dot).
        if core.len() >= 3 && is_top_dot(core[0]) {
            let td_b = nbox(core[0]).3;
            // A1a: [td, hp, st, ..tail]
            if core.len() >= 4 {
                let (l, t, r, b) = nbox(core[1]);
                let (p0, p1) = (np0(core[1]), np1(core[1]));
                let (pk_x, pk_y) = max_nx(core[1]);
                if l <= 0.08
                    && r >= 0.72
                    && (r - l) >= 0.70
                    && (0.14f64.max(td_b - 0.04)..=0.36).contains(&t)
                    && (0.66..=0.84).contains(&b)
                    && p0[0] <= 0.32
                    && p0[1] <= t + 0.10
                    && pk_x >= 0.72
                    && pk_x >= p0[0] + 0.45
                    && pk_y <= t + 0.14
                    && p1[0] <= 0.12
                    && p1[1] >= b - 0.06
                    && is_low_stem(core[2], t + 0.16)
                {
                    let sb = nbox(core[2]);
                    if let Some(tag) = check_tail(&core[3..], 0.5 * (sb.0 + sb.2), pk_y) {
                        return Some(match tag {
                            "shi" => "shi_A1a",
                            _ => "yi_A1a",
                        });
                    }
                }
            }
            // A1b: [td, hzs, ..(fw_tail | lp + tail)]
            {
                let (l, t, r, b) = nbox(core[1]);
                let (p0, p1) = (np0(core[1]), np1(core[1]));
                let (pk_x, pk_y) = max_nx(core[1]);
                if l <= 0.30
                    && r >= 0.66
                    && (r - l) >= 0.52
                    && (0.14f64.max(td_b - 0.04)..=0.38).contains(&t)
                    && b >= 0.94
                    && p0[0] <= 0.32
                    && p0[1] <= t + 0.10
                    && pk_x >= 0.66
                    && pk_x >= p0[0] + 0.42
                    && pk_y <= t + 0.14
                    && (0.42..=0.74).contains(&p1[0])
                    && p1[1] >= 0.94
                {
                    if let Some(tag) = check_fw_tail(&core[2..], p1[0], pk_y) {
                        return Some(match tag {
                            "shi_fw" => "shi_fw_A1b",
                            _ => "yi_fw_A1b",
                        });
                    }
                    if core.len() >= 4
                        && is_low_pie(core[2], pk_y)
                        && let Some(tag) = check_tail(&core[3..], p1[0], pk_y)
                    {
                        return Some(match tag {
                            "shi" => "shi_A1b",
                            _ => "yi_A1b",
                        });
                    }
                }
            }
            // A2 / A3: [td, br, ...]
            if core.len() >= 4 && is_top_bar(core[1], 0.38) {
                let (_, br_t, _, br_b) = nbox(core[1]);
                // A2: [td, br, fp, st, ..tail]
                if core.len() >= 5 {
                    let (l, t, r, b) = nbox(core[2]);
                    let (p0, p1) = (np0(core[2]), np1(core[2]));
                    if l <= 0.10
                        && r >= 0.68
                        && (r - l) >= 0.65
                        && (br_t - 0.04..=br_b + 0.08).contains(&t)
                        && (0.66..=0.84).contains(&b)
                        && p0[0] >= 0.65
                        && p1[0] <= 0.12
                        && p1[1] >= p0[1] + 0.34
                        && is_low_stem(core[3], br_b + 0.12)
                    {
                        let sb = nbox(core[3]);
                        if let Some(tag) = check_tail(&core[4..], 0.5 * (sb.0 + sb.2), br_b) {
                            return Some(match tag {
                                "shi" => "shi_A2",
                                _ => "yi_A2",
                            });
                        }
                    }
                }
                // A3: [td, br, ps, ..(fw_tail | lp + tail)]
                {
                    let (l, t, r, b) = nbox(core[2]);
                    let (p0, p1) = (np0(core[2]), np1(core[2]));
                    if (0.42..=0.66).contains(&l)
                        && r >= 0.72
                        && (r - l) <= 0.42
                        && (br_t - 0.04..=br_b + 0.08).contains(&t)
                        && b >= 0.94
                        && p0[0] >= 0.70
                        && p0[1] <= t + 0.08
                        && (0.44..=0.70).contains(&p1[0])
                        && p1[1] >= 0.94
                        && p0[0] >= p1[0] + 0.10
                    {
                        if let Some(tag) = check_fw_tail(&core[3..], p1[0], br_b) {
                            return Some(match tag {
                                "shi_fw" => "shi_fw_A3",
                                _ => "yi_fw_A3",
                            });
                        }
                        if core.len() >= 5
                            && is_low_pie(core[3], br_b)
                            && nbox(core[3]).1 >= br_b + 0.08
                            && let Some(tag) = check_tail(&core[4..], p1[0], br_b)
                        {
                            return Some(match tag {
                                "shi" => "shi_A3",
                                _ => "yi_A3",
                            });
                        }
                    }
                }
            }
        }

        // Family B checks (canonical order: core[1] == top_bar).
        if core.len() >= 3 && is_top_bar(core[1], 0.30) {
            let br_b = nbox(core[1]).3;
            let (l, t, r, b) = nbox(core[0]);
            let (p0, p1) = (np0(core[0]), np1(core[0]));
            let (pk_x, pk_y) = max_nx(core[0]);
            // B1: [dp, br, st, ..tail]
            if core.len() >= 4
                && t <= 0.04
                && (0.66..=0.82).contains(&b)
                && l <= 0.15
                && r >= 0.72
                && (0.28..=0.72).contains(&p0[0])
                && p0[1] <= 0.05
                && pk_x >= 0.72f64.max(p0[0] + 0.18)
                && (0.08..=0.34).contains(&pk_y)
                && (pk_y - br_b).abs() <= 0.14
                && p1[0] <= 0.16
                && p1[1] >= 0.66
                && is_low_stem(core[2], br_b + 0.14)
            {
                let sb = nbox(core[2]);
                if let Some(tag) = check_tail(&core[3..], 0.5 * (sb.0 + sb.2), br_b) {
                    return Some(match tag {
                        "shi" => "shi_B1",
                        _ => "yi_B1",
                    });
                }
            }
            // B2: [ds, br, ..(fw_tail | lp + tail)]
            if t <= 0.04
                && b >= 0.94
                && (0.22..=0.56).contains(&(r - l))
                && (0.24..=0.72).contains(&p0[0])
                && p0[1] <= 0.05
                && pk_x >= 0.72f64.max(p0[0] + 0.18)
                && pk_x >= p1[0] + 0.10
                && (0.08..=0.34).contains(&pk_y)
                && (pk_y - br_b).abs() <= 0.14
                && (0.44..=0.74).contains(&p1[0])
                && p1[1] >= 0.94
            {
                if let Some(tag) = check_fw_tail(&core[2..], p1[0], br_b) {
                    return Some(match tag {
                        "shi_fw" => "shi_fw_B2",
                        _ => "yi_fw_B2",
                    });
                }
                if core.len() >= 4
                    && is_low_pie(core[2], br_b)
                    && let Some(tag) = check_tail(&core[3..], p1[0], br_b)
                {
                    return Some(match tag {
                        "shi" => "shi_B2",
                        _ => "yi_B2",
                    });
                }
            }
        }
        None
    };

    let targets: Vec<char> =
        "社神礼视福祝祖祥祈祠祸禄禅禧祀祺祷初被补衬衫袖裙裤裕裸袜袍襟袱褂褐褪木禾米火水氵忄讠方户尸广厂疒永衣表林村树校根和科种程稳粉精糖施旅族洗海清良郎说读请词王丰土牛生车马虫石贝页斤女子"
            .chars()
            .collect();
    let batch_text = targets
        .iter()
        .map(char::to_string)
        .collect::<Vec<_>>()
        .join("\n---\n");

    let p64 = run_pages(batch_text.clone(), 64.0, 7, false);
    let by64 = |c: char| &p64[targets.iter().position(|&x| x == c).unwrap()];
    for (c, range, allow_stub, expected) in [
        ('祥', 0..4, false, "shi_B1"),
        ('祈', 0..5, true, "shi_B2"),
        ('禅', 0..4, false, "shi_B1"),
        ('被', 0..4, false, "shi_B2"),
        ('袖', 0..5, true, "shi_A1b"),
        ('裤', 0..4, false, "shi_B2"),
        ('襟', 0..4, false, "shi_B2"),
        ('褪', 0..5, false, "yi_B2"),
    ] {
        assert_eq!(
            check_shi_yi_subcell(&by64(c)[range.clone()], allow_stub),
            Some(expected),
            "{c} (64px) {range:?}"
        );
    }

    let p80 = run_pages(batch_text.clone(), 80.0, 7, false);
    let by80 = |c: char| &p80[targets.iter().position(|&x| x == c).unwrap()];
    for (c, range, allow_stub, expected) in [
        ('礼', 0..4, false, "shi_fw_A3"),
        ('祥', 0..4, false, "shi_B1"),
        ('禅', 0..4, false, "shi_B1"),
        ('禧', 0..4, false, "shi_B1"),
        ('祀', 0..5, false, "shi_A1a"),
        ('祷', 0..4, false, "shi_A1a"),
        ('初', 0..6, false, "yi_A1b"),
        ('补', 0..6, false, "yi_B1"),
        ('衫', 0..4, false, "yi_fw_A1b"),
        ('裕', 0..5, true, "shi_B2"),
    ] {
        assert_eq!(
            check_shi_yi_subcell(&by80(c)[range.clone()], allow_stub),
            Some(expected),
            "{c} (80px) {range:?}"
        );
    }

    let p64m = run_pages(batch_text.clone(), 64.0, 7, true);
    let by64m = |c: char| &p64m[targets.iter().position(|&x| x == c).unwrap()];
    for (c, range, allow_stub, expected) in [
        ('礼', 0..4, false, "shi_fw_A3"),
        ('祥', 0..4, false, "shi_B1"),
        ('裙', 0..4, false, "shi_B2"),
        ('裸', 0..4, false, "shi_B2"),
        ('袜', 0..5, true, "shi_A1b"),
    ] {
        assert_eq!(
            check_shi_yi_subcell(&by64m(c)[range.clone()], allow_stub),
            Some(expected),
            "{c} (64px, m14) {range:?}"
        );
    }

    let p80m = run_pages(batch_text, 80.0, 7, true);
    let by80m = |c: char| &p80m[targets.iter().position(|&x| x == c).unwrap()];
    for (c, range, allow_stub, expected) in [
        ('礼', 0..3, false, "shi_fw_A1b"),
        ('视', 0..3, false, "shi_fw_A1b"),
        ('祖', 0..4, false, "shi_B1"),
        ('祥', 0..4, false, "shi_B1"),
        ('祀', 0..4, false, "shi_fw_A3"),
        ('祷', 0..4, false, "shi_A1a"),
        ('裕', 0..4, false, "shi_B2"),
        ('袍', 0..6, false, "yi_A1a"),
    ] {
        assert_eq!(
            check_shi_yi_subcell(&by80m(c)[range.clone()], allow_stub),
            Some(expected),
            "{c} (80px, m14) {range:?}"
        );
    }

    let negs: Vec<char> =
        "木禾米火水氵忄讠方户尸广厂疒永衣表林村树校根和科种程稳粉精糖施旅族洗海清良郎说读请词王丰土牛生车马虫石贝页斤女子"
            .chars()
            .collect();
    for (label, pages) in [
        ("64px", &p64),
        ("80px", &p80),
        ("64px, m14", &p64m),
        ("80px, m14", &p80m),
    ] {
        for neg in &negs {
            let st = &pages[targets.iter().position(|x| x == neg).unwrap()];
            for win_len in 3..=7 {
                for w in st.windows(win_len) {
                    assert!(
                        check_shi_yi_subcell(w, true).is_none(),
                        "{neg} ({label}) negative window(len={win_len}) matched Rule 0a-16"
                    );
                }
            }
        }
    }
}

#[test]
fn rule_0a17_jin_compounds_real_font_order() {
    use handwriting_core::writerstudio::{Compensation, Mode, Options, generate};
    use handwriting_core::{
        Cancellation, FontBook, LayoutStyle, Limits, Parameters, RenderRequest,
    };
    use serde_json::Value;
    use std::path::Path;

    let font_path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/font_assets/霞鹜文楷.ttf");
    let font_bytes = std::fs::read(&font_path).expect("bundled LXGW WenKai font");
    let fonts = FontBook::new(&font_bytes, &[]).expect("load FontBook");

    let run_pages =
        |text: String, font_size: f32, seed: u64, margin_14mm: bool| -> Vec<Vec<Vec<[f64; 2]>>> {
            let params = if margin_14mm {
                let scale = 1036.0f32 / 1000.0;
                Parameters {
                    width: Some(1036),
                    height: Some(420),
                    font_size: font_size * scale,
                    line_spacing: (font_size * 1.9).round() * scale,
                    left_margin: 98.0,
                    right_margin: 98.0,
                    top_margin: 98.0,
                    bottom_margin: 98.0,
                    layout_style: LayoutStyle::Homework,
                    strikethrough_probability: 0.0,
                    seed,
                    preview: false,
                    ..Parameters::default()
                }
            } else {
                Parameters {
                    width: Some(1000),
                    height: Some(405),
                    font_size,
                    line_spacing: (font_size * 1.9).round(),
                    layout_style: LayoutStyle::Homework,
                    strikethrough_probability: 0.0,
                    seed,
                    preview: false,
                    ..Parameters::default()
                }
            };
            let options = Options {
                width_mm: 148.0,
                pen_mm: 0.35,
                compensation: Compensation::Off,
                mode: Mode::Hybrid,
                dot_dab: false,
                page: None,
            };
            let req = RenderRequest {
                text,
                params,
                fonts: fonts.clone(),
                limits: Limits::default(),
                background: None,
                extra_backgrounds: Vec::new(),
            };
            let book = generate(&req, options, &Cancellation::default(), |_| Ok(())).unwrap();
            let mut buf = Vec::new();
            book.write_plotter_json(&mut buf, &Cancellation::default())
                .unwrap();
            let json: Value = serde_json::from_slice(&buf).unwrap();
            json["pages"]
                .as_array()
                .unwrap()
                .iter()
                .map(|pg| {
                    let mut out = Vec::new();
                    for blk in pg["blocks"].as_array().unwrap() {
                        for st in blk["strokes"].as_array().unwrap() {
                            if st["kind"].as_str() == Some("extra") {
                                continue;
                            }
                            let pts: Vec<[f64; 2]> = st["pts"]
                                .as_array()
                                .unwrap()
                                .iter()
                                .map(|p| [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()])
                                .collect();
                            if pts.len() >= 2 {
                                out.push(pts);
                            }
                        }
                    }
                    out
                })
                .collect()
        };

    type GroupEntry = ([f64; 2], [f64; 2], (f64, f64, f64, f64));
    let bbox_iter = |pts: &[[f64; 2]]| -> (f64, f64, f64, f64) {
        let mut l = f64::INFINITY;
        let mut t = f64::INFINITY;
        let mut r = f64::NEG_INFINITY;
        let mut b = f64::NEG_INFINITY;
        for p in pts {
            l = l.min(p[0]);
            t = t.min(p[1]);
            r = r.max(p[0]);
            b = b.max(p[1]);
        }
        (l, t, r, b)
    };

    // Mirrors `Rule 0a-17` canonical order verification on normalized plotter-json strokes.
    let check_jin_subcell = |sub: &[Vec<[f64; 2]>],
                             allow_stub: bool,
                             verify_stub_slot: bool|
     -> Option<&'static str> {
        if !(5..=7).contains(&sub.len()) {
            return None;
        }
        let n_sub = sub.len();
        let mut parents: Vec<usize> = (0..n_sub).collect();
        let find = |parents: &mut [usize], mut i: usize| -> usize {
            while parents[i] != i {
                parents[i] = parents[parents[i]];
                i = parents[i];
            }
            i
        };
        for i in 0..n_sub {
            let ei = [sub[i][0], *sub[i].last().unwrap()];
            for (j, sj) in sub.iter().enumerate().skip(i + 1) {
                let ej = [sj[0], *sj.last().unwrap()];
                let connected = ei
                    .iter()
                    .any(|a| ej.iter().any(|b| (a[0] - b[0]).hypot(a[1] - b[1]) <= 0.205));
                if connected {
                    let p = find(&mut parents, i);
                    let q = find(&mut parents, j);
                    parents[p.max(q)] = p.min(q);
                }
            }
        }
        let mut buckets: Vec<Vec<usize>> = vec![Vec::new(); n_sub];
        for i in 0..n_sub {
            buckets[find(&mut parents, i)].push(i);
        }
        buckets.retain(|g| !g.is_empty());
        if !(5..=7).contains(&buckets.len()) {
            return None;
        }
        let entries: Vec<GroupEntry> = buckets
            .iter()
            .map(|idxs| {
                let p0 = sub[idxs[0]][0];
                let p1 = *sub[*idxs.last().unwrap()].last().unwrap();
                let mut l = f64::INFINITY;
                let mut t = f64::INFINITY;
                let mut r = f64::NEG_INFINITY;
                let mut b = f64::NEG_INFINITY;
                for &idx in idxs {
                    let (gl, gt, gr, gb) = bbox_iter(&sub[idx]);
                    l = l.min(gl);
                    t = t.min(gt);
                    r = r.max(gr);
                    b = b.max(gb);
                }
                (p0, p1, (l, t, r, b))
            })
            .collect();
        let cl = entries.iter().map(|e| e.2.0).fold(f64::INFINITY, f64::min);
        let ct = entries.iter().map(|e| e.2.1).fold(f64::INFINITY, f64::min);
        let cr = entries
            .iter()
            .map(|e| e.2.2)
            .fold(f64::NEG_INFINITY, f64::max);
        let cb = entries
            .iter()
            .map(|e| e.2.3)
            .fold(f64::NEG_INFINITY, f64::max);
        let cw = cr - cl;
        let ch = cb - ct;
        if cw < 1.4 || ch < 2.5 || ch < 1.35 * cw {
            return None;
        }
        let mut stubs: Vec<(GroupEntry, usize)> = Vec::new();
        let mut core: Vec<GroupEntry> = Vec::new();
        for (idx, e) in entries.into_iter().enumerate() {
            let (w, h) = (e.2.2 - e.2.0, e.2.3 - e.2.1);
            if w <= 0.14 * cw && h <= 0.08 * ch {
                stubs.push((e, idx));
            } else {
                core.push(e);
            }
        }
        if stubs.len() > 1 || (!allow_stub && !stubs.is_empty()) || !(5..=6).contains(&core.len()) {
            return None;
        }
        if let Some((sb, st_idx)) = stubs.first().copied() {
            let near = core.iter().any(|cb| {
                sb.2.0 <= cb.2.2 + 0.10 * cw
                    && sb.2.2 >= cb.2.0 - 0.10 * cw
                    && sb.2.1 <= cb.2.3 + 0.10 * ch
                    && sb.2.3 >= cb.2.1 - 0.10 * ch
            });
            if !near {
                return None;
            }
            if verify_stub_slot {
                let (sx, sy) = (0.5 * (sb.2.0 + sb.2.2), 0.5 * (sb.2.1 + sb.2.3));
                let best_pos = core
                    .iter()
                    .enumerate()
                    .min_by(|(_, a), (_, b)| {
                        let dist2 = |cb: &GroupEntry| {
                            let px = sx.clamp(cb.2.0, cb.2.2);
                            let py = sy.clamp(cb.2.1, cb.2.3);
                            (sx - px).powi(2) + (sy - py).powi(2)
                        };
                        dist2(a).total_cmp(&dist2(b))
                    })
                    .map(|(i, _)| i)
                    .unwrap();
                if st_idx != best_pos + 1 {
                    return None;
                }
            }
        }
        let nbox = |e: GroupEntry| {
            (
                (e.2.0 - cl) / cw,
                (e.2.1 - ct) / ch,
                (e.2.2 - cl) / cw,
                (e.2.3 - ct) / ch,
            )
        };
        let np0 = |e: GroupEntry| [(e.0[0] - cl) / cw, (e.0[1] - ct) / ch];
        let np1 = |e: GroupEntry| [(e.1[0] - cl) / cw, (e.1[1] - ct) / ch];

        let is_pie = |e: GroupEntry| {
            let (l, t, r, b) = nbox(e);
            let (p0, p1) = (np0(e), np1(e));
            t <= 0.06
                && l <= 0.12
                && (0.28..=0.56).contains(&b)
                && (0.24..=0.68).contains(&(r - l))
                && (0.24..=0.52).contains(&(b - t))
                && p0[0] >= p1[0] + 0.20
                && p1[1] >= p0[1] + 0.20
                && p1[0] <= 0.16
        };
        let is_hbar = |e: GroupEntry| {
            let (l, t, r, b) = nbox(e);
            let (p0, p1) = (np0(e), np1(e));
            (b - t) <= 0.12
                && (r - l) >= 0.30
                && t >= 0.08
                && b <= 0.74
                && (p1[0] - p0[0]).abs() >= 0.24
                && (p1[1] - p0[1]).abs() <= 0.10
        };
        let is_stem = |e: GroupEntry| {
            let (l, t, r, b) = nbox(e);
            let (p0, p1) = (np0(e), np1(e));
            let cx = 0.5 * (l + r);
            (r - l) <= 0.42
                && (0.24..=0.80).contains(&cx)
                && (0.26..=0.55).contains(&t)
                && b >= 0.86
                && (b - t) >= 0.38
                && p1[1] >= p0[1] + 0.32
                && (p1[0] - p0[0]).abs() <= 0.38
        };
        let is_ti = |e: GroupEntry| {
            let (l, t, r, b) = nbox(e);
            let (p0, p1) = (np0(e), np1(e));
            let diag_ok = (p1[0] >= p0[0] + 0.20 && p0[1] >= p1[1] + 0.05)
                || (p0[0] >= p1[0] + 0.20 && p1[1] >= p0[1] + 0.05);
            t >= 0.72
                && b >= 0.92
                && r >= 0.80
                && (0.24..=0.76).contains(&(r - l))
                && (0.06..=0.24).contains(&(b - t))
                && diag_ok
        };
        let is_stem_ti = |e: GroupEntry| {
            let (l, t, r, b) = nbox(e);
            let (p0, p1) = (np0(e), np1(e));
            (0.28..=0.72).contains(&(r - l))
                && r >= 0.80
                && (0.26..=0.55).contains(&t)
                && b >= 0.92
                && (0.24..=0.72).contains(&p0[0])
                && p0[1] <= t + 0.08
                && p1[0] >= p0[0] + 0.18
                && (0.76..=0.96).contains(&p1[1])
                && p1[1] <= b - 0.05
        };

        if !is_pie(core[0]) || !is_hbar(core[1]) || !is_hbar(core[2]) || !is_hbar(core[3]) {
            return None;
        }
        let top_b = nbox(core[1]);
        let mid_b = nbox(core[2]);
        let low_b = nbox(core[3]);
        if top_b.0 < 0.16
            || !(0.10..=0.30).contains(&top_b.1)
            || low_b.1 < 0.50
            || mid_b.1 - top_b.1 < 0.08
            || low_b.1 - mid_b.1 < 0.08
        {
            return None;
        }
        let st_b = nbox(core[4]);
        let st_x = np0(core[4])[0];
        if st_b.1 < top_b.3 - 0.04
            || st_b.1 > mid_b.3 + 0.06
            || st_b.3 < low_b.3 + 0.18
            || !(low_b.0 - 0.04..=low_b.2 + 0.04).contains(&st_x)
        {
            return None;
        }
        if core.len() == 6 && is_stem(core[4]) && is_ti(core[5]) {
            Some("jin_split")
        } else if core.len() == 5 && is_stem_ti(core[4]) {
            Some("jin_fused")
        } else {
            None
        }
    };

    let targets: Vec<char> =
        "针钢铁铜银锁错镜钟钱钉钓钙钠钛铝铅锡锦键锅锋锤锻镀镇链锣铲钻铃铭钧锐销锈镁锌铺锯饭饮饿馆饼饺蚀饰行往待得很律他们仁什化代任和科种程稳林村树校牛物特牧生失矢知短矩车轮软石破社礼视祥初补衫竹气王丰土干平年"
            .chars()
            .collect();
    let batch_text = targets
        .iter()
        .map(char::to_string)
        .collect::<Vec<_>>()
        .join("\n---\n");

    let p64 = run_pages(batch_text.clone(), 64.0, 7, false);
    let by64 = |c: char| &p64[targets.iter().position(|&x| x == c).unwrap()];
    for (c, range, allow_stub, expected) in [
        ('铜', 0..6, false, "jin_split"),
        ('锁', 0..6, false, "jin_split"),
        ('锡', 0..6, false, "jin_split"),
        ('铃', 0..6, false, "jin_split"),
    ] {
        assert_eq!(
            check_jin_subcell(&by64(c)[range.clone()], allow_stub, true),
            Some(expected),
            "{c} (64px) {range:?}"
        );
    }

    let p80 = run_pages(batch_text.clone(), 80.0, 7, false);
    let by80 = |c: char| &p80[targets.iter().position(|&x| x == c).unwrap()];
    for (c, range, allow_stub, expected) in [
        ('钢', 0..6, false, "jin_split"),
        ('银', 0..6, false, "jin_split"),
        ('钓', 0..6, false, "jin_split"),
        ('钠', 0..6, false, "jin_split"),
        ('锈', 0..6, false, "jin_split"),
        ('锌', 0..6, false, "jin_split"),
    ] {
        assert_eq!(
            check_jin_subcell(&by80(c)[range.clone()], allow_stub, true),
            Some(expected),
            "{c} (80px) {range:?}"
        );
    }

    let p64m = run_pages(batch_text.clone(), 64.0, 7, true);
    let by64m = |c: char| &p64m[targets.iter().position(|&x| x == c).unwrap()];
    for (c, range, allow_stub, expected) in [
        ('铜', 0..6, false, "jin_split"),
        ('钻', 1..7, false, "jin_split"),
        ('钧', 0..6, false, "jin_split"),
    ] {
        assert_eq!(
            check_jin_subcell(&by64m(c)[range.clone()], allow_stub, true),
            Some(expected),
            "{c} (64px, m14) {range:?}"
        );
    }

    let p80m = run_pages(batch_text, 80.0, 7, true);
    let by80m = |c: char| &p80m[targets.iter().position(|&x| x == c).unwrap()];
    for (c, range, allow_stub, expected) in [
        ('银', 0..6, false, "jin_split"),
        ('钟', 0..6, false, "jin_split"),
        ('钱', 0..6, false, "jin_split"),
        ('钉', 0..7, true, "jin_split"),
        ('钠', 0..6, false, "jin_split"),
        ('铅', 0..6, false, "jin_split"),
        ('锦', 0..6, false, "jin_split"),
    ] {
        assert_eq!(
            check_jin_subcell(&by80m(c)[range.clone()], allow_stub, true),
            Some(expected),
            "{c} (80px, m14) {range:?}"
        );
    }

    let negs: Vec<char> =
        "饭饮饿馆饼饺蚀饰行往待得很律他们仁什化代任和科种程稳林村树校牛物特牧生失矢知短矩车轮软石破社礼视祥初补衫竹气王丰土干平年"
            .chars()
            .collect();
    for (label, pages) in [
        ("64px", &p64),
        ("80px", &p80),
        ("64px, m14", &p64m),
        ("80px, m14", &p80m),
    ] {
        for neg in &negs {
            let st = &pages[targets.iter().position(|x| x == neg).unwrap()];
            for win_len in 5..=7 {
                for w in st.windows(win_len) {
                    assert!(
                        check_jin_subcell(w, true, false).is_none(),
                        "{neg} ({label}) negative window(len={win_len}) matched Rule 0a-17"
                    );
                }
            }
        }
    }
}

#[test]
fn rule_0a18_er_compounds_real_font_order() {
    use handwriting_core::writerstudio::{Compensation, Mode, Options, generate};
    use handwriting_core::{
        Cancellation, FontBook, LayoutStyle, Limits, Parameters, RenderRequest,
    };
    use serde_json::Value;
    use std::path::Path;

    let font_path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/font_assets/霞鹜文楷.ttf");
    let font_bytes = std::fs::read(&font_path).expect("bundled LXGW WenKai font");
    let fonts = FontBook::new(&font_bytes, &[]).expect("load FontBook");

    let run_pages =
        |text: String, font_size: f32, seed: u64, margin_14mm: bool| -> Vec<Vec<Vec<[f64; 2]>>> {
            let params = if margin_14mm {
                let scale = 1036.0f32 / 1000.0;
                Parameters {
                    width: Some(1036),
                    height: Some(420),
                    font_size: font_size * scale,
                    line_spacing: (font_size * 1.9).round() * scale,
                    left_margin: 98.0,
                    right_margin: 98.0,
                    top_margin: 98.0,
                    bottom_margin: 98.0,
                    layout_style: LayoutStyle::Homework,
                    strikethrough_probability: 0.0,
                    seed,
                    preview: false,
                    ..Parameters::default()
                }
            } else {
                Parameters {
                    width: Some(1000),
                    height: Some(405),
                    font_size,
                    line_spacing: (font_size * 1.9).round(),
                    layout_style: LayoutStyle::Homework,
                    strikethrough_probability: 0.0,
                    seed,
                    preview: false,
                    ..Parameters::default()
                }
            };
            let options = Options {
                width_mm: 148.0,
                pen_mm: 0.35,
                compensation: Compensation::Off,
                mode: Mode::Hybrid,
                dot_dab: false,
                page: None,
            };
            let req = RenderRequest {
                text,
                params,
                fonts: fonts.clone(),
                limits: Limits::default(),
                background: None,
                extra_backgrounds: Vec::new(),
            };
            let book = generate(&req, options, &Cancellation::default(), |_| Ok(())).unwrap();
            let mut buf = Vec::new();
            book.write_plotter_json(&mut buf, &Cancellation::default())
                .unwrap();
            let json: Value = serde_json::from_slice(&buf).unwrap();
            json["pages"]
                .as_array()
                .unwrap()
                .iter()
                .map(|pg| {
                    let mut out = Vec::new();
                    for blk in pg["blocks"].as_array().unwrap() {
                        for st in blk["strokes"].as_array().unwrap() {
                            if st["kind"].as_str() == Some("extra") {
                                continue;
                            }
                            let pts: Vec<[f64; 2]> = st["pts"]
                                .as_array()
                                .unwrap()
                                .iter()
                                .map(|p| [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()])
                                .collect();
                            if pts.len() >= 2 {
                                out.push(pts);
                            }
                        }
                    }
                    out
                })
                .collect()
        };

    type GroupEntry = ([f64; 2], [f64; 2], (f64, f64, f64, f64));
    let bbox_iter = |pts: &[[f64; 2]]| -> (f64, f64, f64, f64) {
        let mut l = f64::INFINITY;
        let mut t = f64::INFINITY;
        let mut r = f64::NEG_INFINITY;
        let mut b = f64::NEG_INFINITY;
        for p in pts {
            l = l.min(p[0]);
            t = t.min(p[1]);
            r = r.max(p[0]);
            b = b.max(p[1]);
        }
        (l, t, r, b)
    };

    // Mirrors `Rule 0a-18` canonical order verification on normalized plotter-json strokes.
    let check_er_subcell =
        |sub: &[Vec<[f64; 2]>], allow_stub: bool, verify_stub_slot: bool| -> bool {
            if !(6..=7).contains(&sub.len()) {
                return false;
            }
            let n_sub = sub.len();
            let mut parents: Vec<usize> = (0..n_sub).collect();
            let find = |parents: &mut [usize], mut i: usize| -> usize {
                while parents[i] != i {
                    parents[i] = parents[parents[i]];
                    i = parents[i];
                }
                i
            };
            for i in 0..n_sub {
                let ei = [sub[i][0], *sub[i].last().unwrap()];
                for (j, sj) in sub.iter().enumerate().skip(i + 1) {
                    let ej = [sj[0], *sj.last().unwrap()];
                    let connected = ei
                        .iter()
                        .any(|a| ej.iter().any(|b| (a[0] - b[0]).hypot(a[1] - b[1]) <= 0.205));
                    if connected {
                        let p = find(&mut parents, i);
                        let q = find(&mut parents, j);
                        parents[p.max(q)] = p.min(q);
                    }
                }
            }
            let mut buckets: Vec<Vec<usize>> = vec![Vec::new(); n_sub];
            for i in 0..n_sub {
                buckets[find(&mut parents, i)].push(i);
            }
            buckets.retain(|g| !g.is_empty());
            if !(6..=7).contains(&buckets.len()) {
                return false;
            }
            let entries: Vec<GroupEntry> = buckets
                .iter()
                .map(|idxs| {
                    let p0 = sub[idxs[0]][0];
                    let p1 = *sub[*idxs.last().unwrap()].last().unwrap();
                    let mut l = f64::INFINITY;
                    let mut t = f64::INFINITY;
                    let mut r = f64::NEG_INFINITY;
                    let mut b = f64::NEG_INFINITY;
                    for &idx in idxs {
                        let (gl, gt, gr, gb) = bbox_iter(&sub[idx]);
                        l = l.min(gl);
                        t = t.min(gt);
                        r = r.max(gr);
                        b = b.max(gb);
                    }
                    (p0, p1, (l, t, r, b))
                })
                .collect();
            let cl = entries.iter().map(|e| e.2.0).fold(f64::INFINITY, f64::min);
            let ct = entries.iter().map(|e| e.2.1).fold(f64::INFINITY, f64::min);
            let cr = entries
                .iter()
                .map(|e| e.2.2)
                .fold(f64::NEG_INFINITY, f64::max);
            let cb = entries
                .iter()
                .map(|e| e.2.3)
                .fold(f64::NEG_INFINITY, f64::max);
            let cw = cr - cl;
            let ch = cb - ct;
            if cw < 1.4 || ch < 2.2 || ch < 0.48 * cw {
                return false;
            }
            let mut stubs: Vec<(GroupEntry, usize)> = Vec::new();
            let mut core: Vec<GroupEntry> = Vec::new();
            for (idx, e) in entries.into_iter().enumerate() {
                let (w, h) = (e.2.2 - e.2.0, e.2.3 - e.2.1);
                if w <= 0.14 * cw && h <= 0.08 * ch {
                    stubs.push((e, idx));
                } else {
                    core.push(e);
                }
            }
            if stubs.len() > 1 || (!allow_stub && !stubs.is_empty()) || core.len() != 6 {
                return false;
            }
            if let Some((sb, st_idx)) = stubs.first().copied() {
                let near = core.iter().any(|cb| {
                    sb.2.0 <= cb.2.2 + 0.10 * cw
                        && sb.2.2 >= cb.2.0 - 0.10 * cw
                        && sb.2.1 <= cb.2.3 + 0.10 * ch
                        && sb.2.3 >= cb.2.1 - 0.10 * ch
                });
                if !near {
                    return false;
                }
                if verify_stub_slot {
                    let (sx, sy) = (0.5 * (sb.2.0 + sb.2.2), 0.5 * (sb.2.1 + sb.2.3));
                    let best_pos = core
                        .iter()
                        .enumerate()
                        .min_by(|(_, a), (_, b)| {
                            let dist2 = |cb: &GroupEntry| {
                                let px = sx.clamp(cb.2.0, cb.2.2);
                                let py = sy.clamp(cb.2.1, cb.2.3);
                                (sx - px).powi(2) + (sy - py).powi(2)
                            };
                            dist2(a).total_cmp(&dist2(b))
                        })
                        .map(|(i, _)| i)
                        .unwrap();
                    if st_idx != best_pos + 1 {
                        return false;
                    }
                }
            }
            let nbox = |e: GroupEntry| {
                (
                    (e.2.0 - cl) / cw,
                    (e.2.1 - ct) / ch,
                    (e.2.2 - cl) / cw,
                    (e.2.3 - ct) / ch,
                )
            };
            let np0 = |e: GroupEntry| [(e.0[0] - cl) / cw, (e.0[1] - ct) / ch];
            let np1 = |e: GroupEntry| [(e.1[0] - cl) / cw, (e.1[1] - ct) / ch];
            let is_hbar = |e: GroupEntry| {
                let (_, t, _, b) = nbox(e);
                let (p0, p1) = (np0(e), np1(e));
                (b - t) <= 0.18 && (p1[0] - p0[0]).abs() >= 0.14 && (p1[1] - p0[1]).abs() <= 0.18
            };
            let is_vstem = |e: GroupEntry| {
                let (l, t, r, b) = nbox(e);
                let (p0, p1) = (np0(e), np1(e));
                (r - l) <= 0.24 && (b - t) >= 0.45 && p1[1] >= p0[1] + 0.40
            };

            let tbb = nbox(core[0]);
            let lsb = nbox(core[1]);
            let b1 = nbox(core[2]);
            let b2 = nbox(core[3]);
            let bb = nbox(core[4]);
            let rsb = nbox(core[5]);
            if !is_hbar(core[0])
                || tbb.1 > 0.08
                || (tbb.2 - tbb.0) < 0.62
                || tbb.0 > 0.16
                || tbb.2 < 0.78
            {
                return false;
            }
            if !is_vstem(core[5])
                || rsb.1 > tbb.3 + 0.08
                || rsb.3 < 0.92
                || !(0.50..=0.90).contains(&(0.5 * (rsb.0 + rsb.2)))
            {
                return false;
            }
            if !is_vstem(core[1])
                || lsb.1 > tbb.3 + 0.08
                || !(0.52..=rsb.3 - 0.12).contains(&lsb.3)
                || !(0.12..=0.48).contains(&(0.5 * (lsb.0 + lsb.2)))
            {
                return false;
            }
            let ls_cx = 0.5 * (lsb.0 + lsb.2);
            let rs_cx = 0.5 * (rsb.0 + rsb.2);
            if ls_cx >= rs_cx - 0.22 || tbb.0 > ls_cx - 0.10 || tbb.2 < rs_cx + 0.06 {
                return false;
            }
            if !is_hbar(core[2]) || !is_hbar(core[3]) || !is_hbar(core[4]) {
                return false;
            }
            if b1.1 <= tbb.3 + 0.04 || b2.1 <= b1.1 + 0.08 || bb.1 <= b2.1 + 0.06 {
                return false;
            }
            for ib in [b1, b2] {
                if ib.0 < ls_cx - 0.10
                    || ib.2 > rs_cx + 0.10
                    || (ib.2 - ib.0) < 0.45 * (rs_cx - ls_cx)
                    || (ib.2 - ib.0) > (rs_cx - ls_cx) + 0.20
                {
                    return false;
                }
            }
            bb.0 <= ls_cx - 0.08
                && bb.0 <= 0.14
                && bb.2 >= rs_cx - 0.06
                && bb.3 <= rsb.3 - 0.10
                && lsb.3 >= b2.3 + 0.04
                && lsb.3 <= bb.3 + 0.08
        };

    let targets: Vec<char> =
        "耳取职联聪聆耻耶聊聚闻圣耸聂耿耽聘聋辑饵目日口田且具直真县贝见页甘其身自白百首面由甲申四皿车虫石王丰土干平井开门间问同周用月丹册肉内再而西亚工木林禾社礼祥初补衫非冉串"
            .chars()
            .collect();
    let batch_text = targets
        .iter()
        .map(char::to_string)
        .collect::<Vec<_>>()
        .join("\n---\n");

    let p64 = run_pages(batch_text.clone(), 64.0, 7, false);
    let by64 = |c: char| &p64[targets.iter().position(|&x| x == c).unwrap()];
    for (c, range) in [
        ('耳', 0..6),
        ('聪', 0..6),
        ('聆', 0..6),
        ('耶', 0..6),
        ('闻', 3..9),
        ('耸', 4..10),
        ('聘', 0..6),
        ('聋', 6..12),
    ] {
        assert!(
            check_er_subcell(&by64(c)[range.clone()], false, true),
            "{c} (64px) {range:?} must match Rule 0a-18 canonical order"
        );
    }

    let p80 = run_pages(batch_text.clone(), 80.0, 7, false);
    let by80 = |c: char| &p80[targets.iter().position(|&x| x == c).unwrap()];
    for (c, range) in [
        ('耳', 0..6),
        ('取', 0..6),
        ('聪', 0..6),
        ('耻', 0..6),
        ('耶', 0..6),
        ('耸', 4..10),
        ('耿', 0..6),
        ('聘', 0..6),
    ] {
        assert!(
            check_er_subcell(&by80(c)[range.clone()], false, true),
            "{c} (80px) {range:?} must match Rule 0a-18 canonical order"
        );
    }

    let p64m = run_pages(batch_text.clone(), 64.0, 7, true);
    let by64m = |c: char| &p64m[targets.iter().position(|&x| x == c).unwrap()];
    for (c, range) in [('耳', 0..6), ('职', 0..6), ('聪', 0..6), ('聘', 0..6)] {
        assert!(
            check_er_subcell(&by64m(c)[range.clone()], false, true),
            "{c} (64px, m14) {range:?} must match Rule 0a-18 canonical order"
        );
    }

    let p80m = run_pages(batch_text, 80.0, 7, true);
    let by80m = |c: char| &p80m[targets.iter().position(|&x| x == c).unwrap()];
    for (c, range) in [
        ('耳', 0..6),
        ('职', 0..6),
        ('联', 0..6),
        ('聆', 0..6),
        ('耻', 0..6),
        ('耿', 0..6),
        ('耽', 0..6),
        ('聘', 0..6),
        ('辑', 8..14),
    ] {
        assert!(
            check_er_subcell(&by80m(c)[range.clone()], false, true),
            "{c} (80px, m14) {range:?} must match Rule 0a-18 canonical order"
        );
    }

    let negs: Vec<char> =
        "目日口田且具直真县贝见页甘其身自白百首面由甲申四皿车虫石王丰土干平井开门间问同周用月丹册肉内再而西亚工木林禾社礼祥初补衫非冉串"
            .chars()
            .collect();
    for (label, pages) in [
        ("64px", &p64),
        ("80px", &p80),
        ("64px, m14", &p64m),
        ("80px, m14", &p80m),
    ] {
        for neg in &negs {
            let st = &pages[targets.iter().position(|x| x == neg).unwrap()];
            for win_len in 6..=7 {
                for w in st.windows(win_len) {
                    assert!(
                        !check_er_subcell(w, true, false),
                        "{neg} ({label}) negative window(len={win_len}) matched Rule 0a-18"
                    );
                }
            }
        }
    }
}

#[test]
fn rule_0a19_shi_arrow_compounds_real_font_order() {
    use handwriting_core::writerstudio::{Compensation, Mode, Options, generate};
    use handwriting_core::{
        Cancellation, FontBook, LayoutStyle, Limits, Parameters, RenderRequest,
    };
    use serde_json::Value;
    use std::path::Path;

    let font_path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/font_assets/霞鹜文楷.ttf");
    let font_bytes = std::fs::read(&font_path).expect("bundled LXGW WenKai font");
    let fonts = FontBook::new(&font_bytes, &[]).expect("load FontBook");

    let run_pages =
        |text: String, font_size: f32, seed: u64, margin_14mm: bool| -> Vec<Vec<Vec<[f64; 2]>>> {
            let params = if margin_14mm {
                let scale = 1036.0f32 / 1000.0;
                Parameters {
                    width: Some(1036),
                    height: Some(420),
                    font_size: font_size * scale,
                    line_spacing: (font_size * 1.9).round() * scale,
                    left_margin: 98.0,
                    right_margin: 98.0,
                    top_margin: 98.0,
                    bottom_margin: 98.0,
                    layout_style: LayoutStyle::Homework,
                    strikethrough_probability: 0.0,
                    seed,
                    preview: false,
                    ..Parameters::default()
                }
            } else {
                Parameters {
                    width: Some(1000),
                    height: Some(405),
                    font_size,
                    line_spacing: (font_size * 1.9).round(),
                    layout_style: LayoutStyle::Homework,
                    strikethrough_probability: 0.0,
                    seed,
                    preview: false,
                    ..Parameters::default()
                }
            };
            let options = Options {
                width_mm: 148.0,
                pen_mm: 0.35,
                compensation: Compensation::Off,
                mode: Mode::Hybrid,
                dot_dab: false,
                page: None,
            };
            let req = RenderRequest {
                text,
                params,
                fonts: fonts.clone(),
                limits: Limits::default(),
                background: None,
                extra_backgrounds: Vec::new(),
            };
            let book = generate(&req, options, &Cancellation::default(), |_| Ok(())).unwrap();
            let mut buf = Vec::new();
            book.write_plotter_json(&mut buf, &Cancellation::default())
                .unwrap();
            let json: Value = serde_json::from_slice(&buf).unwrap();
            json["pages"]
                .as_array()
                .unwrap()
                .iter()
                .map(|pg| {
                    let mut out = Vec::new();
                    for blk in pg["blocks"].as_array().unwrap() {
                        for st in blk["strokes"].as_array().unwrap() {
                            if st["kind"].as_str() == Some("extra") {
                                continue;
                            }
                            let pts: Vec<[f64; 2]> = st["pts"]
                                .as_array()
                                .unwrap()
                                .iter()
                                .map(|p| [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()])
                                .collect();
                            if pts.len() >= 2 {
                                out.push(pts);
                            }
                        }
                    }
                    out
                })
                .collect()
        };

    // Mirrors `route.rs` `groups()` 0.205 mm endpoint chaining and `Rule 0a-19`.
    let check_shi_arrow_subcell =
        |sub: &[Vec<[f64; 2]>], allow_stub: bool, verify_stub_slot: bool| -> bool {
            let n = sub.len();
            if n < 5 {
                return false;
            }
            let mut parent: Vec<usize> = (0..n).collect();
            let find = |parent: &mut [usize], mut x: usize| -> usize {
                while parent[x] != x {
                    parent[x] = parent[parent[x]];
                    x = parent[x];
                }
                x
            };
            let tol2 = 0.205f64 * 0.205;
            for (i, si) in sub.iter().enumerate() {
                let ei = [si[0], *si.last().unwrap()];
                for (j, sj) in sub.iter().enumerate().skip(i + 1) {
                    let ej = [sj[0], *sj.last().unwrap()];
                    let connected = ei.iter().any(|p| {
                        ej.iter().any(|q| {
                            let dx = p[0] - q[0];
                            let dy = p[1] - q[1];
                            dx * dx + dy * dy <= tol2
                        })
                    });
                    if connected {
                        let ri = find(&mut parent, i);
                        let rj = find(&mut parent, j);
                        if ri != rj {
                            parent[rj] = ri;
                        }
                    }
                }
            }
            struct GroupEntry {
                left: f64,
                top: f64,
                right: f64,
                bottom: f64,
                p0: [f64; 2],
                p1: [f64; 2],
            }
            let mut group_order: Vec<usize> = Vec::new();
            let mut group_members: Vec<Vec<usize>> = Vec::new();
            for i in 0..n {
                let r = find(&mut parent, i);
                if let Some(pos) = group_order.iter().position(|&x| x == r) {
                    group_members[pos].push(i);
                } else {
                    group_order.push(r);
                    group_members.push(vec![i]);
                }
            }
            let cell: Vec<GroupEntry> = group_members
                .into_iter()
                .map(|idxs| {
                    let mut left = f64::INFINITY;
                    let mut top = f64::INFINITY;
                    let mut right = f64::NEG_INFINITY;
                    let mut bottom = f64::NEG_INFINITY;
                    for &idx in &idxs {
                        for p in &sub[idx] {
                            left = left.min(p[0]);
                            top = top.min(p[1]);
                            right = right.max(p[0]);
                            bottom = bottom.max(p[1]);
                        }
                    }
                    GroupEntry {
                        left,
                        top,
                        right,
                        bottom,
                        p0: sub[idxs[0]][0],
                        p1: *sub[*idxs.last().unwrap()].last().unwrap(),
                    }
                })
                .collect();
            if !(5..=6).contains(&cell.len()) {
                return false;
            }
            let c_left = cell.iter().map(|b| b.left).fold(f64::INFINITY, f64::min);
            let c_top = cell.iter().map(|b| b.top).fold(f64::INFINITY, f64::min);
            let c_right = cell
                .iter()
                .map(|b| b.right)
                .fold(f64::NEG_INFINITY, f64::max);
            let c_bottom = cell
                .iter()
                .map(|b| b.bottom)
                .fold(f64::NEG_INFINITY, f64::max);
            let cw = c_right - c_left;
            let ch = c_bottom - c_top;
            if cw < 1.4 || ch < 2.2 || ch < 0.65 * cw {
                return false;
            }

            let mut stub_ids = Vec::new();
            let mut core_ids = Vec::new();
            for (i, b) in cell.iter().enumerate() {
                if (b.right - b.left) <= 0.14 * cw && (b.bottom - b.top) <= 0.08 * ch {
                    stub_ids.push(i);
                } else {
                    core_ids.push(i);
                }
            }
            if (!allow_stub && !stub_ids.is_empty()) || stub_ids.len() > 1 || core_ids.len() != 5 {
                return false;
            }
            if let Some(&si) = stub_ids.first() {
                let sb = &cell[si];
                let adj = core_ids.iter().any(|&ci| {
                    let cb = &cell[ci];
                    sb.left <= cb.right + 0.10 * cw
                        && sb.right >= cb.left - 0.10 * cw
                        && sb.top <= cb.bottom + 0.10 * ch
                        && sb.bottom >= cb.top - 0.10 * ch
                });
                if !adj {
                    return false;
                }
            }

            let nbox = |i: usize| -> (f64, f64, f64, f64) {
                let b = &cell[i];
                (
                    (b.left - c_left) / cw,
                    (b.top - c_top) / ch,
                    (b.right - c_left) / cw,
                    (b.bottom - c_top) / ch,
                )
            };
            let npt = |p: [f64; 2]| -> [f64; 2] { [(p[0] - c_left) / cw, (p[1] - c_top) / ch] };
            let endpoints = |i: usize| -> ([f64; 2], [f64; 2]) {
                let p0 = npt(cell[i].p0);
                let p1 = npt(cell[i].p1);
                if p0[1] <= p1[1] { (p0, p1) } else { (p1, p0) }
            };
            let is_hbar = |i: usize| -> bool {
                let (_, t, _, b) = nbox(i);
                let p0 = npt(cell[i].p0);
                let p1 = npt(cell[i].p1);
                let dx = (p1[0] - p0[0]).abs();
                let dy = (p1[1] - p0[1]).abs();
                dx >= 0.22 && dy <= 0.26 * dx && (b - t) <= 0.22
            };

            let mut hbars: Vec<usize> = core_ids.iter().copied().filter(|&i| is_hbar(i)).collect();
            if hbars.len() != 2 {
                return false;
            }
            hbars.sort_by(|&a, &b| {
                let ba = nbox(a);
                let bb = nbox(b);
                (0.5 * (ba.1 + ba.3)).total_cmp(&(0.5 * (bb.1 + bb.3)))
            });
            let (ub, lb) = (hbars[0], hbars[1]);
            let (ubb, lbb) = (nbox(ub), nbox(lb));
            if ubb.1 < 0.08
                || ubb.3 > 0.46
                || lbb.1 < ubb.3 + 0.10
                || lbb.1 > 0.68
                || (ubb.2 - ubb.0) > (lbb.2 - lbb.0) + 0.06
                || lbb.0 > 0.22
                || lbb.2 < 0.72
            {
                return false;
            }

            let rem: Vec<usize> = core_ids
                .iter()
                .copied()
                .filter(|&i| i != ub && i != lb)
                .collect();
            let sps: Vec<usize> = rem
                .iter()
                .copied()
                .filter(|&i| {
                    let (t, bot) = endpoints(i);
                    let b = nbox(i);
                    b.1 <= 0.06
                        && ubb.1 >= b.1 + 0.08
                        && b.3 >= ubb.1 + 0.06
                        && b.3 <= lbb.3 + 0.08
                        && t[0] >= bot[0] + 0.07
                        && b.0 <= ubb.0 + 0.14
                        && b.2 <= 0.72
                        && b.2 <= ubb.2 - 0.10
                        && ubb.0 >= b.0 + 0.08
                        && ubb.0 <= b.2 + 0.14
                })
                .collect();
            if sps.len() != 1 {
                return false;
            }
            let sp = sps[0];
            let spb = nbox(sp);
            let r2: Vec<usize> = rem.into_iter().filter(|&i| i != sp).collect();
            if r2.len() != 2
                || r2
                    .iter()
                    .any(|&j| nbox(j).1 < ubb.1 - 0.04 || nbox(j).1 < spb.1 + 0.06)
            {
                return false;
            }

            let mps: Vec<usize> = r2
                .iter()
                .copied()
                .filter(|&i| {
                    let (t, bot) = endpoints(i);
                    let b = nbox(i);
                    b.1 >= ubb.1 - 0.04
                        && b.1 <= lbb.1 + 0.03
                        && b.3 >= 0.80
                        && b.3 >= lbb.3 + 0.20
                        && t[0] >= bot[0] + 0.16
                        && b.0 <= 0.36
                })
                .collect();
            let drs: Vec<usize> = r2
                .iter()
                .copied()
                .filter(|&i| {
                    let (t, bot) = endpoints(i);
                    let b = nbox(i);
                    b.1 >= lbb.1 - 0.06
                        && b.3 >= 0.70
                        && bot[0] >= t[0] + 0.12
                        && t[0] >= 0.30
                        && b.2 >= 0.68
                })
                .collect();
            let mut expected_core = if mps.len() == 1 && drs.len() == 1 && mps[0] != drs[0] {
                vec![sp, ub, lb, mps[0], drs[0]]
            } else {
                let xdrs: Vec<usize> = r2
                    .iter()
                    .copied()
                    .filter(|&i| {
                        let (t, bot) = endpoints(i);
                        let b = nbox(i);
                        b.1 >= ubb.1 - 0.04
                            && b.1 <= ubb.3 + 0.08
                            && b.3 >= 0.70
                            && b.3 >= lbb.3 + 0.16
                            && bot[0] >= t[0] + 0.12
                            && (0.30..=0.68).contains(&t[0])
                            && b.2 >= 0.68
                    })
                    .collect();
                let lmps: Vec<usize> = r2
                    .iter()
                    .copied()
                    .filter(|&i| {
                        let (t, bot) = endpoints(i);
                        let b = nbox(i);
                        b.1 >= lbb.1 - 0.04
                            && b.1 <= lbb.3 + 0.24
                            && b.3 >= 0.80
                            && b.3 >= lbb.3 + 0.20
                            && t[0] >= bot[0] + 0.15
                            && b.0 <= 0.36
                    })
                    .collect();
                if xdrs.len() != 1 || lmps.len() != 1 || xdrs[0] == lmps[0] {
                    return false;
                }
                let (xdr, lmp) = (xdrs[0], lmps[0]);
                let (_, xdr_bot) = endpoints(xdr);
                let (lmp_top, _) = endpoints(lmp);
                if lmp_top[0] > xdr_bot[0] - 0.08 {
                    return false;
                }
                vec![sp, ub, lb, xdr, lmp]
            };

            if verify_stub_slot {
                if let Some(&st_id) = stub_ids.first() {
                    let sb = &cell[st_id];
                    let sc = [0.5 * (sb.left + sb.right), 0.5 * (sb.top + sb.bottom)];
                    let best_pos = expected_core
                        .iter()
                        .enumerate()
                        .min_by(|(_, a), (_, b)| {
                            let da = {
                                let p = cell[**a].p1;
                                (p[0] - sc[0]).hypot(p[1] - sc[1])
                            };
                            let db = {
                                let p = cell[**b].p1;
                                (p[0] - sc[0]).hypot(p[1] - sc[1])
                            };
                            da.total_cmp(&db)
                        })
                        .map(|(idx, _)| idx)
                        .unwrap();
                    expected_core.insert(best_pos + 1, st_id);
                }
                expected_core == (0..cell.len()).collect::<Vec<usize>>()
            } else {
                true
            }
        };

    // Exact 83-char batch shared with compare_corpus_r35.py & render_r35.py (POS=16, NEG=67).
    let targets: Vec<char> =
        "矢知短矮矫矩疾痴疑族簇侯候矣智嫉失跌铁秩迭夫天大犬太牛物特牧生午朱禾和科木林千升手毛气钅针铜银先选洗告无央车轮石破社礼视祥初补衫耳取聪目日口田且甘其白百王丰土干平井开"
            .chars()
            .collect();
    assert_eq!(targets.len(), 83);
    let batch_text = targets
        .iter()
        .map(|c| c.to_string())
        .collect::<Vec<_>>()
        .join("\n---\n");

    let p64 = run_pages(batch_text.clone(), 64.0, 7, false);
    let by64 = |c: char| &p64[targets.iter().position(|&x| x == c).unwrap()];
    for (c, range) in [
        ('矢', 0..5),
        ('短', 0..5),
        ('矮', 0..5),
        ('痴', 5..10),
        ('侯', 4..9),
        ('矣', 3..8),
        ('嫉', 9..14),
    ] {
        assert!(
            check_shi_arrow_subcell(&by64(c)[range.clone()], false, true),
            "{c} (64px) {range:?} must match Rule 0a-19 canonical order"
        );
    }

    let p80 = run_pages(batch_text.clone(), 80.0, 7, false);
    let by80 = |c: char| &p80[targets.iter().position(|&x| x == c).unwrap()];
    for (c, range) in [
        ('矢', 0..5),
        ('短', 0..5),
        ('矫', 0..5),
        ('矩', 0..5),
        ('侯', 4..9),
    ] {
        assert!(
            check_shi_arrow_subcell(&by80(c)[range.clone()], false, true),
            "{c} (80px) {range:?} must match Rule 0a-19 canonical order"
        );
    }

    let p64m = run_pages(batch_text.clone(), 64.0, 7, true);
    let by64m = |c: char| &p64m[targets.iter().position(|&x| x == c).unwrap()];
    for (c, range) in [('矢', 0..5), ('短', 0..5), ('矣', 3..8)] {
        assert!(
            check_shi_arrow_subcell(&by64m(c)[range.clone()], false, true),
            "{c} (64px, m14) {range:?} must match Rule 0a-19 canonical order"
        );
    }

    let p80m = run_pages(batch_text, 80.0, 7, true);
    let by80m = |c: char| &p80m[targets.iter().position(|&x| x == c).unwrap()];
    for (c, range) in [
        ('矢', 0..5),
        ('短', 0..5),
        ('矩', 0..5),
        ('疾', 5..10),
        ('痴', 5..10),
        ('嫉', 8..13),
    ] {
        assert!(
            check_shi_arrow_subcell(&by80m(c)[range.clone()], false, true),
            "{c} (80px, m14) {range:?} must match Rule 0a-19 canonical order"
        );
    }

    let negs: Vec<char> =
        "失跌铁秩迭夫天大犬太牛物特牧生午朱禾和科木林千升手毛气钅针铜银先选洗告无央车轮石破社礼视祥初补衫耳取聪目日口田且甘其白百王丰土干平井开"
            .chars()
            .collect();
    assert_eq!(negs.len(), 67);
    for (label, pages) in [
        ("64px", &p64),
        ("80px", &p80),
        ("64px, m14", &p64m),
        ("80px, m14", &p80m),
    ] {
        for neg in &negs {
            let st = &pages[targets.iter().position(|x| x == neg).unwrap()];
            for win_len in 5..=6 {
                for w in st.windows(win_len) {
                    assert!(
                        !check_shi_arrow_subcell(w, true, false),
                        "{neg} ({label}) negative window(len={win_len}) matched Rule 0a-19"
                    );
                }
            }
        }
    }
}

#[test]
fn rule_0a20_li_compounds_real_font_order() {
    use handwriting_core::writerstudio::{Compensation, Mode, Options, generate};
    use handwriting_core::{
        Cancellation, FontBook, LayoutStyle, Limits, Parameters, RenderRequest,
    };
    use serde_json::Value;
    use std::path::Path;

    let font_path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/font_assets/霞鹜文楷.ttf");
    let font_bytes = std::fs::read(&font_path).expect("bundled LXGW WenKai font");
    let fonts = FontBook::new(&font_bytes, &[]).expect("load FontBook");

    let run_pages =
        |text: String, font_size: f32, seed: u64, margin_14mm: bool| -> Vec<Vec<Vec<[f64; 2]>>> {
            let params = if margin_14mm {
                let scale = 1036.0f32 / 1000.0;
                Parameters {
                    width: Some(1036),
                    height: Some(420),
                    font_size: font_size * scale,
                    line_spacing: (font_size * 1.9).round() * scale,
                    left_margin: 98.0,
                    right_margin: 98.0,
                    top_margin: 98.0,
                    bottom_margin: 98.0,
                    layout_style: LayoutStyle::Homework,
                    strikethrough_probability: 0.0,
                    seed,
                    preview: false,
                    ..Parameters::default()
                }
            } else {
                Parameters {
                    width: Some(1000),
                    height: Some(405),
                    font_size,
                    line_spacing: (font_size * 1.9).round(),
                    layout_style: LayoutStyle::Homework,
                    strikethrough_probability: 0.0,
                    seed,
                    preview: false,
                    ..Parameters::default()
                }
            };
            let options = Options {
                width_mm: 148.0,
                pen_mm: 0.35,
                compensation: Compensation::Off,
                mode: Mode::Hybrid,
                dot_dab: false,
                page: None,
            };
            let req = RenderRequest {
                text,
                params,
                fonts: fonts.clone(),
                limits: Limits::default(),
                background: None,
                extra_backgrounds: Vec::new(),
            };
            let book = generate(&req, options, &Cancellation::default(), |_| Ok(())).unwrap();
            let mut buf = Vec::new();
            book.write_plotter_json(&mut buf, &Cancellation::default())
                .unwrap();
            let json: Value = serde_json::from_slice(&buf).unwrap();
            json["pages"]
                .as_array()
                .unwrap()
                .iter()
                .map(|pg| {
                    let mut out = Vec::new();
                    for blk in pg["blocks"].as_array().unwrap() {
                        for st in blk["strokes"].as_array().unwrap() {
                            if st["kind"].as_str() == Some("extra") {
                                continue;
                            }
                            let pts: Vec<[f64; 2]> = st["pts"]
                                .as_array()
                                .unwrap()
                                .iter()
                                .map(|p| [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()])
                                .collect();
                            if pts.len() >= 2 {
                                out.push(pts);
                            }
                        }
                    }
                    out
                })
                .collect::<Vec<_>>()
        };

    // Mirrors `route.rs` `groups()` 0.205 mm endpoint chaining and `try_rule_0a20_li` 1:1.
    // Note: `.plotter.json` coordinates already use top-down `y` (`cur_yd = cur[1]`).
    let check_li_subcell = |sub: &[Vec<[f64; 2]>],
                            prev_end: Option<[f64; 2]>,
                            allow_stub: bool,
                            verify_stub_slot: bool|
     -> bool {
        let n = sub.len();
        if !(4..=6).contains(&n) {
            return false;
        }
        let mut parent: Vec<usize> = (0..n).collect();
        let find = |parent: &mut [usize], mut x: usize| -> usize {
            while parent[x] != x {
                parent[x] = parent[parent[x]];
                x = parent[x];
            }
            x
        };
        let tol2 = 0.205f64 * 0.205;
        for (i, si) in sub.iter().enumerate() {
            let ei = [si[0], *si.last().unwrap()];
            for (j, sj) in sub.iter().enumerate().skip(i + 1) {
                let ej = [sj[0], *sj.last().unwrap()];
                let connected = ei.iter().any(|p| {
                    ej.iter().any(|q| {
                        let dx = p[0] - q[0];
                        let dy = p[1] - q[1];
                        dx * dx + dy * dy <= tol2
                    })
                });
                if connected {
                    let ri = find(&mut parent, i);
                    let rj = find(&mut parent, j);
                    if ri != rj {
                        parent[rj] = ri;
                    }
                }
            }
        }
        struct GroupEntry {
            left: f64,
            top: f64,
            right: f64,
            bottom: f64,
            p0: [f64; 2],
            p1: [f64; 2],
        }
        let mut group_order: Vec<usize> = Vec::new();
        let mut group_members: Vec<Vec<usize>> = Vec::new();
        for i in 0..n {
            let r = find(&mut parent, i);
            if let Some(pos) = group_order.iter().position(|&x| x == r) {
                group_members[pos].push(i);
            } else {
                group_order.push(r);
                group_members.push(vec![i]);
            }
        }
        let cell: Vec<GroupEntry> = group_members
            .into_iter()
            .map(|idxs| {
                let mut left = f64::INFINITY;
                let mut top = f64::INFINITY;
                let mut right = f64::NEG_INFINITY;
                let mut bottom = f64::NEG_INFINITY;
                for &idx in &idxs {
                    for p in &sub[idx] {
                        left = left.min(p[0]);
                        top = top.min(p[1]);
                        right = right.max(p[0]);
                        bottom = bottom.max(p[1]);
                    }
                }
                GroupEntry {
                    left,
                    top,
                    right,
                    bottom,
                    p0: sub[idxs[0]][0],
                    p1: *sub[*idxs.last().unwrap()].last().unwrap(),
                }
            })
            .collect();
        if !(4..=6).contains(&cell.len()) {
            return false;
        }
        let c_left = cell.iter().map(|b| b.left).fold(f64::INFINITY, f64::min);
        let c_top = cell.iter().map(|b| b.top).fold(f64::INFINITY, f64::min);
        let c_right = cell
            .iter()
            .map(|b| b.right)
            .fold(f64::NEG_INFINITY, f64::max);
        let c_bottom = cell
            .iter()
            .map(|b| b.bottom)
            .fold(f64::NEG_INFINITY, f64::max);
        let cw = c_right - c_left;
        let ch = c_bottom - c_top;
        if cw < 1.4 || ch < 1.1 || ch < 0.22 * cw {
            return false;
        }
        let mut stub_ids = Vec::new();
        let mut core_ids = Vec::new();
        for (i, b) in cell.iter().enumerate() {
            if (b.right - b.left) <= 0.12 * cw && (b.bottom - b.top) <= 0.06 * ch {
                stub_ids.push(i);
            } else {
                core_ids.push(i);
            }
        }
        if (!allow_stub && !stub_ids.is_empty()) || stub_ids.len() > 1 {
            return false;
        }
        if let Some(&si) = stub_ids.first() {
            let sb = &cell[si];
            let adj = core_ids.iter().any(|&ci| {
                let cb = &cell[ci];
                sb.left <= cb.right + 0.10 * cw
                    && sb.right >= cb.left - 0.10 * cw
                    && sb.top <= cb.bottom + 0.10 * ch
                    && sb.bottom >= cb.top - 0.10 * ch
            });
            if !adj {
                return false;
            }
        }

        let nbox = |i: usize| -> (f64, f64, f64, f64) {
            let b = &cell[i];
            (
                (b.left - c_left) / cw,
                (b.top - c_top) / ch,
                (b.right - c_left) / cw,
                (b.bottom - c_top) / ch,
            )
        };
        let npt = |p: [f64; 2]| -> [f64; 2] { [(p[0] - c_left) / cw, (p[1] - c_top) / ch] };
        let endpoints = |i: usize| -> ([f64; 2], [f64; 2]) {
            let p0 = npt(cell[i].p0);
            let p1 = npt(cell[i].p1);
            if p0[1] <= p1[1] { (p0, p1) } else { (p1, p0) }
        };
        let is_hbar_or_ti = |i: usize| -> bool {
            let (_, t, _, b) = nbox(i);
            let p0 = npt(cell[i].p0);
            let p1 = npt(cell[i].p1);
            let dx = (p1[0] - p0[0]).abs();
            let dy = (p1[1] - p0[1]).abs();
            let bh = b - t;
            if dx < 0.42 || bh > 0.30 {
                return false;
            }
            (dy <= 0.26 * dx && bh <= 0.24) || (t >= 0.52 && dy <= 0.42 * dx)
        };
        let is_hbar_or_ti_4 = |i: usize| -> bool {
            let (_, t, _, b) = nbox(i);
            let p0 = npt(cell[i].p0);
            let p1 = npt(cell[i].p1);
            let dx = (p1[0] - p0[0]).abs();
            let dy = (p1[1] - p0[1]).abs();
            let bh = b - t;
            if dx < 0.42 || bh > 0.34 {
                return false;
            }
            (dy <= 0.26 * dx && bh <= 0.28) || (t >= 0.52 && dy <= 0.42 * dx)
        };

        let mut expected_core =
            if prev_end.is_none() && core_ids.len() == 5 && ch >= 1.6 && ch >= 0.32 * cw {
                let mut bars: Vec<usize> = core_ids
                    .iter()
                    .copied()
                    .filter(|&i| is_hbar_or_ti(i))
                    .collect();
                if bars.len() != 2 {
                    return false;
                }
                bars.sort_by(|&a, &b| {
                    let ba = nbox(a);
                    let bb = nbox(b);
                    (0.5 * (ba.1 + ba.3)).total_cmp(&(0.5 * (bb.1 + bb.3)))
                });
                let (ub, bb) = (bars[0], bars[1]);
                let (ubb, bbb) = (nbox(ub), nbox(bb));
                let ub_w = ubb.2 - ubb.0;
                if (ubb.3 - ubb.1) > 0.25
                    || ubb.1 < 0.12
                    || ubb.3 > 0.56
                    || ub_w < 0.45
                    || bbb.1 < ubb.3 + 0.18
                    || bbb.3 < 0.86
                    || bbb.0 > ubb.0 + 0.08
                    || bbb.2 < ubb.2 - 0.08
                    || (bbb.2 - bbb.0) < ub_w - 0.06
                {
                    return false;
                }
                let rem: Vec<usize> = core_ids
                    .iter()
                    .copied()
                    .filter(|&i| i != ub && i != bb)
                    .collect();
                if rem.len() != 3 {
                    return false;
                }
                let tds: Vec<usize> = rem
                    .iter()
                    .copied()
                    .filter(|&i| {
                        let b = nbox(i);
                        let cx = 0.5 * (b.0 + b.2);
                        b.1 <= 0.06
                            && ubb.1 >= b.1 + 0.10
                            && b.3 <= ubb.3 + 0.08
                            && (b.2 - b.0) <= 0.28
                            && (ubb.0 + 0.15 * ub_w..=ubb.2 - 0.15 * ub_w).contains(&cx)
                            && (0.26..=0.74).contains(&cx)
                    })
                    .collect();
                if tds.len() != 1 {
                    return false;
                }
                let td = tds[0];
                let mut r2: Vec<usize> = rem.into_iter().filter(|&i| i != td).collect();
                if r2.len() != 2 {
                    return false;
                }
                r2.sort_by(|&a, &b| {
                    let ba = nbox(a);
                    let bb = nbox(b);
                    (0.5 * (ba.0 + ba.2)).total_cmp(&(0.5 * (bb.0 + bb.2)))
                });
                let (ld, rp) = (r2[0], r2[1]);
                let (ldb, rpb) = (nbox(ld), nbox(rp));
                let ld_cx = 0.5 * (ldb.0 + ldb.2);
                let rp_cx = 0.5 * (rpb.0 + rpb.2);
                if ld_cx + 0.10 > rp_cx
                    || ldb.0 < bbb.0 + 0.03
                    || ldb.0 < ubb.0 - 0.04
                    || rpb.2 > bbb.2 - 0.03
                    || rpb.2 > ubb.2 + 0.04
                {
                    return false;
                }
                for b in [ldb, rpb] {
                    let cy = 0.5 * (b.1 + b.3);
                    if b.1 < ubb.1 - 0.03
                        || cy <= ubb.3 - 0.02
                        || b.3 > bbb.3 + 0.05
                        || cy >= bbb.1 + 0.06
                        || (b.2 - b.0) > 0.36
                    {
                        return false;
                    }
                }
                let (ld_t, ld_b) = endpoints(ld);
                let (rp_t, rp_b) = endpoints(rp);
                if ld_b[0] < ld_t[0] - 0.06 || rp_t[0] < rp_b[0] - 0.04 {
                    return false;
                }
                vec![td, ub, ld, rp, bb]
            } else if let Some(cur) = prev_end
                && core_ids.len() == 4
            {
                let cur_x = cur[0];
                let cur_yd = cur[1];
                if !(c_left + 0.25 * cw..=c_left + 0.75 * cw).contains(&cur_x)
                    || !(c_top - 0.95 * ch..=c_top + 0.30 * ch).contains(&cur_yd)
                {
                    return false;
                }
                let mut bars: Vec<usize> = core_ids
                    .iter()
                    .copied()
                    .filter(|&i| is_hbar_or_ti_4(i))
                    .collect();
                if bars.len() != 2 {
                    return false;
                }
                bars.sort_by(|&a, &b| {
                    let ba = nbox(a);
                    let bb = nbox(b);
                    (0.5 * (ba.1 + ba.3)).total_cmp(&(0.5 * (bb.1 + bb.3)))
                });
                let (ub, bb) = (bars[0], bars[1]);
                let (ubb, bbb) = (nbox(ub), nbox(bb));
                let ub_w = ubb.2 - ubb.0;
                if ubb.1 > 0.14
                    || ubb.3 > 0.42
                    || (ubb.3 - ubb.1) > 0.30
                    || ub_w < 0.45
                    || !(c_left + (ubb.0 + 0.12 * ub_w) * cw..=c_left + (ubb.2 - 0.12 * ub_w) * cw)
                        .contains(&cur_x)
                    || bbb.1 < ubb.3 + 0.18
                    || bbb.3 < 0.85
                    || bbb.0 > ubb.0 + 0.08
                    || bbb.2 < ubb.2 - 0.08
                    || (bbb.2 - bbb.0) < ub_w - 0.06
                {
                    return false;
                }
                let mut r2: Vec<usize> = core_ids
                    .iter()
                    .copied()
                    .filter(|&i| i != ub && i != bb)
                    .collect();
                if r2.len() != 2 {
                    return false;
                }
                r2.sort_by(|&a, &b| {
                    let ba = nbox(a);
                    let bb = nbox(b);
                    (0.5 * (ba.0 + ba.2)).total_cmp(&(0.5 * (bb.0 + bb.2)))
                });
                let (ld, rp) = (r2[0], r2[1]);
                let (ldb, rpb) = (nbox(ld), nbox(rp));
                let ld_cx = 0.5 * (ldb.0 + ldb.2);
                let rp_cx = 0.5 * (rpb.0 + rpb.2);
                if ld_cx + 0.10 > rp_cx
                    || ldb.0 < bbb.0 + 0.08
                    || ldb.0 < ubb.0 - 0.04
                    || rpb.2 > bbb.2 - 0.08
                    || rpb.2 > ubb.2 + 0.04
                {
                    return false;
                }
                for b in [ldb, rpb] {
                    let cy = 0.5 * (b.1 + b.3);
                    if b.1 < ubb.1 - 0.05
                        || cy <= ubb.3 - 0.04
                        || b.3 > bbb.3 + 0.06
                        || cy >= bbb.1 + 0.08
                        || (b.2 - b.0) > 0.36
                        || (b.3 - b.1) > 0.82
                    {
                        return false;
                    }
                }
                let (ld_t, ld_b) = endpoints(ld);
                let (rp_t, rp_b) = endpoints(rp);
                if ld_b[0] < ld_t[0] - 0.06 || rp_t[0] < rp_b[0] - 0.04 {
                    return false;
                }
                vec![ub, ld, rp, bb]
            } else {
                return false;
            };

        if verify_stub_slot {
            if let Some(&st_id) = stub_ids.first() {
                let sb = &cell[st_id];
                let sc = [0.5 * (sb.left + sb.right), 0.5 * (sb.top + sb.bottom)];
                // AABB clamping matching `route.rs::insert_stub_after_nearest_core`.
                let dist2 = |ci: usize| {
                    let cb = &cell[ci];
                    let px = sc[0].clamp(cb.left, cb.right);
                    let py = sc[1].clamp(cb.top, cb.bottom);
                    (sc[0] - px).powi(2) + (sc[1] - py).powi(2)
                };
                let best_pos = expected_core
                    .iter()
                    .enumerate()
                    .min_by(|(_, a), (_, b)| dist2(**a).total_cmp(&dist2(**b)))
                    .map(|(idx, _)| idx)
                    .unwrap();
                expected_core.insert(best_pos + 1, st_id);
            }
            expected_core == (0..cell.len()).collect::<Vec<usize>>()
        } else {
            true
        }
    };

    // Exact 78-char batch shared with compare_corpus_r36.py & render_r36.py (POS=21, NEG=57).
    let targets: Vec<char> =
        "立站端章童竞竭亲音意竟靖竣韵辣新飒韶歆赣产宇宝家定室宣宫空究穴示平半六交文主王玉丰生羊言衣京高享亮皿四目田旦且甘正古石矢失牛车耳贝虫火方女之乏芝市亡玄亥亦齐"
            .chars()
            .collect();
    assert_eq!(targets.len(), 78);
    let batch_text = targets
        .iter()
        .map(|c| c.to_string())
        .collect::<Vec<_>>()
        .join("\n---\n");

    let p64 = run_pages(batch_text.clone(), 64.0, 7, false);
    let p80 = run_pages(batch_text.clone(), 80.0, 7, false);
    let p64m = run_pages(batch_text.clone(), 64.0, 7, true);
    let p80m = run_pages(batch_text, 80.0, 7, true);

    let check_pos = |label: &str, pages: &[Vec<Vec<[f64; 2]>>], c: char, start: usize| {
        let st = &pages[targets.iter().position(|&x| x == c).unwrap()];
        let branch_a =
            start + 5 <= st.len() && check_li_subcell(&st[start..start + 5], None, false, true);
        let branch_b = start + 5 <= st.len()
            && check_li_subcell(
                &st[start + 1..start + 5],
                Some(*st[start].last().unwrap()),
                false,
                true,
            );
        assert!(
            branch_a || branch_b,
            "{c} ({label}) starting at {start} must match Rule 0a-20 canonical order"
        );
    };

    check_pos("64px", &p64, '竟', 0);
    for (c, start) in [('站', 0), ('章', 0), ('竟', 0), ('赣', 0), ('产', 1)] {
        check_pos("80px", &p80, c, start);
    }
    for (c, start) in [('立', 0), ('章', 0)] {
        check_pos("64px, m14", &p64m, c, start);
    }
    for (c, start) in [('站', 0), ('章', 0), ('竟', 0)] {
        check_pos("80px, m14", &p80m, c, start);
    }

    let negs: Vec<char> =
        "宇宝家定室宣宫空究穴示平半六交文主王玉丰生羊言衣京高享亮皿四目田旦且甘正古石矢失牛车耳贝虫火方女之乏芝市亡玄亥亦齐"
            .chars()
            .collect();
    assert_eq!(negs.len(), 57);
    for (label, pages) in [
        ("64px", &p64),
        ("80px", &p80),
        ("64px, m14", &p64m),
        ("80px, m14", &p80m),
    ] {
        for neg in &negs {
            let st = &pages[targets.iter().position(|x| x == neg).unwrap()];
            for win_len in 5..=6 {
                for w in st.windows(win_len) {
                    assert!(
                        !check_li_subcell(w, None, true, false),
                        "{neg} ({label}) negative Branch A window(len={win_len}) matched Rule 0a-20"
                    );
                }
            }
            for win_len in 4..=5 {
                if st.len() > win_len {
                    for k in 1..=st.len() - win_len {
                        assert!(
                            !check_li_subcell(
                                &st[k..k + win_len],
                                Some(*st[k - 1].last().unwrap()),
                                true,
                                false,
                            ),
                            "{neg} ({label}) negative Branch B slice({k}..{}) matched Rule 0a-20",
                            k + win_len
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn rule_0a21_zhou_compounds_real_font_order() {
    use handwriting_core::writerstudio::{Compensation, Mode, Options, generate};
    use handwriting_core::{
        Cancellation, FontBook, LayoutStyle, Limits, Parameters, RenderRequest,
    };
    use serde_json::Value;
    use std::path::Path;

    let font_path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/font_assets/霞鹜文楷.ttf");
    let font_bytes = std::fs::read(&font_path).expect("bundled LXGW WenKai font");
    let fonts = FontBook::new(&font_bytes, &[]).expect("load FontBook");

    let run_pages =
        |text: String, font_size: f32, seed: u64, margin_14mm: bool| -> Vec<Vec<Vec<[f64; 2]>>> {
            let params = if margin_14mm {
                let scale = 1036.0f32 / 1000.0;
                Parameters {
                    width: Some(1036),
                    height: Some(420),
                    font_size: font_size * scale,
                    line_spacing: (font_size * 1.9).round() * scale,
                    left_margin: 98.0,
                    right_margin: 98.0,
                    top_margin: 98.0,
                    bottom_margin: 98.0,
                    layout_style: LayoutStyle::Homework,
                    strikethrough_probability: 0.0,
                    seed,
                    preview: false,
                    ..Parameters::default()
                }
            } else {
                Parameters {
                    width: Some(1000),
                    height: Some(405),
                    font_size,
                    line_spacing: (font_size * 1.9).round(),
                    layout_style: LayoutStyle::Homework,
                    strikethrough_probability: 0.0,
                    seed,
                    preview: false,
                    ..Parameters::default()
                }
            };
            let options = Options {
                width_mm: 148.0,
                pen_mm: 0.35,
                compensation: Compensation::Off,
                mode: Mode::Hybrid,
                dot_dab: false,
                page: None,
            };
            let req = RenderRequest {
                text,
                params,
                fonts: fonts.clone(),
                limits: Limits::default(),
                background: None,
                extra_backgrounds: Vec::new(),
            };
            let book = generate(&req, options, &Cancellation::default(), |_| Ok(())).unwrap();
            let mut buf = Vec::new();
            book.write_plotter_json(&mut buf, &Cancellation::default())
                .unwrap();
            let json: Value = serde_json::from_slice(&buf).unwrap();
            json["pages"]
                .as_array()
                .unwrap()
                .iter()
                .map(|pg| {
                    let mut out = Vec::new();
                    for blk in pg["blocks"].as_array().unwrap() {
                        for st in blk["strokes"].as_array().unwrap() {
                            if st["kind"].as_str() == Some("extra") {
                                continue;
                            }
                            let pts: Vec<[f64; 2]> = st["pts"]
                                .as_array()
                                .unwrap()
                                .iter()
                                .map(|p| [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()])
                                .collect();
                            if pts.len() >= 2 {
                                out.push(pts);
                            }
                        }
                    }
                    out
                })
                .collect()
        };

    // Mirrors `route.rs` `groups()` 0.205 mm endpoint chaining and `Rule 0a-21` 1:1.
    // Note: `.plotter.json` coordinates already use top-down `y`.
    let check_zhou_subcell = |sub: &[Vec<[f64; 2]>],
                              allow_stub: bool,
                              verify_stub_slot: bool|
     -> bool {
        let n = sub.len();
        if !(6..=7).contains(&n) {
            return false;
        }
        let mut parent: Vec<usize> = (0..n).collect();
        let find = |parent: &mut [usize], mut x: usize| -> usize {
            while parent[x] != x {
                parent[x] = parent[parent[x]];
                x = parent[x];
            }
            x
        };
        let tol2 = 0.205f64 * 0.205;
        for (i, si) in sub.iter().enumerate() {
            let ei = [si[0], *si.last().unwrap()];
            for (j, sj) in sub.iter().enumerate().skip(i + 1) {
                let ej = [sj[0], *sj.last().unwrap()];
                let connected = ei.iter().any(|p| {
                    ej.iter().any(|q| {
                        let dx = p[0] - q[0];
                        let dy = p[1] - q[1];
                        dx * dx + dy * dy <= tol2
                    })
                });
                if connected {
                    let ri = find(&mut parent, i);
                    let rj = find(&mut parent, j);
                    if ri != rj {
                        parent[rj] = ri;
                    }
                }
            }
        }
        struct GroupEntry {
            left: f64,
            top: f64,
            right: f64,
            bottom: f64,
            p0: [f64; 2],
            p1: [f64; 2],
            pts: Vec<[f64; 2]>,
        }
        let mut group_order: Vec<usize> = Vec::new();
        let mut group_members: Vec<Vec<usize>> = Vec::new();
        for i in 0..n {
            let r = find(&mut parent, i);
            if let Some(pos) = group_order.iter().position(|&x| x == r) {
                group_members[pos].push(i);
            } else {
                group_order.push(r);
                group_members.push(vec![i]);
            }
        }
        let cell: Vec<GroupEntry> = group_members
            .into_iter()
            .map(|idxs| {
                let mut left = f64::INFINITY;
                let mut top = f64::INFINITY;
                let mut right = f64::NEG_INFINITY;
                let mut bottom = f64::NEG_INFINITY;
                let mut pts = Vec::new();
                for &idx in &idxs {
                    for &p in &sub[idx] {
                        left = left.min(p[0]);
                        top = top.min(p[1]);
                        right = right.max(p[0]);
                        bottom = bottom.max(p[1]);
                        pts.push(p);
                    }
                }
                GroupEntry {
                    left,
                    top,
                    right,
                    bottom,
                    p0: sub[idxs[0]][0],
                    p1: *sub[*idxs.last().unwrap()].last().unwrap(),
                    pts,
                }
            })
            .collect();
        if !(6..=7).contains(&cell.len()) {
            return false;
        }
        let c_left = cell.iter().map(|b| b.left).fold(f64::INFINITY, f64::min);
        let c_top = cell.iter().map(|b| b.top).fold(f64::INFINITY, f64::min);
        let c_right = cell
            .iter()
            .map(|b| b.right)
            .fold(f64::NEG_INFINITY, f64::max);
        let c_bottom = cell
            .iter()
            .map(|b| b.bottom)
            .fold(f64::NEG_INFINITY, f64::max);
        let cw = c_right - c_left;
        let ch = c_bottom - c_top;
        if cw < 1.4 || ch < 2.2 || ch < 0.72 * cw {
            return false;
        }
        let mut stub_ids = Vec::new();
        let mut core_ids = Vec::new();
        for (i, b) in cell.iter().enumerate() {
            if (b.right - b.left) <= 0.12 * cw && (b.bottom - b.top) <= 0.06 * ch {
                stub_ids.push(i);
            } else {
                core_ids.push(i);
            }
        }
        if (!allow_stub && !stub_ids.is_empty()) || stub_ids.len() > 1 || core_ids.len() != 6 {
            return false;
        }
        if let Some(&si) = stub_ids.first() {
            let sb = &cell[si];
            let adj = core_ids.iter().any(|&ci| {
                let cb = &cell[ci];
                sb.left <= cb.right + 0.10 * cw
                    && sb.right >= cb.left - 0.10 * cw
                    && sb.top <= cb.bottom + 0.10 * ch
                    && sb.bottom >= cb.top - 0.10 * ch
            });
            if !adj {
                return false;
            }
        }

        let nbox = |i: usize| -> (f64, f64, f64, f64) {
            let b = &cell[i];
            (
                (b.left - c_left) / cw,
                (b.top - c_top) / ch,
                (b.right - c_left) / cw,
                (b.bottom - c_top) / ch,
            )
        };
        let npt = |p: [f64; 2]| -> [f64; 2] { [(p[0] - c_left) / cw, (p[1] - c_top) / ch] };
        let endpoints = |i: usize| -> ([f64; 2], [f64; 2]) {
            let p0 = npt(cell[i].p0);
            let p1 = npt(cell[i].p1);
            if p0[1] <= p1[1] { (p0, p1) } else { (p1, p0) }
        };

        let bars: Vec<usize> = core_ids
            .iter()
            .copied()
            .filter(|&i| {
                let p0 = npt(cell[i].p0);
                let p1 = npt(cell[i].p1);
                let (pl, pr) = if p0[0] <= p1[0] { (p0, p1) } else { (p1, p0) };
                let dx = (p1[0] - p0[0]).abs();
                let dy = (p1[1] - p0[1]).abs();
                let b = nbox(i);
                let bh = b.3 - b.1;
                let cy = 0.5 * (b.1 + b.3);
                let shape_ok = dx >= 0.58
                    && ((dy <= 0.24 * dx && bh <= 0.20)
                        || (pl[1] >= pr[1] + 0.04 && dy <= 0.44 * dx && bh <= 0.30));
                shape_ok && b.0 <= 0.16 && b.2 >= 0.84 && (0.36..=0.68).contains(&cy)
            })
            .collect();
        if bars.len() != 1 {
            return false;
        }
        let bar = bars[0];
        let bb = nbox(bar);

        let tps: Vec<usize> = core_ids
            .iter()
            .copied()
            .filter(|&i| {
                if i == bar {
                    return false;
                }
                let (t, bot) = endpoints(i);
                let b = nbox(i);
                b.1 <= 0.08
                    && (0.14..=0.34).contains(&b.3)
                    && b.0 >= 0.18
                    && b.2 <= 0.78
                    && (b.2 - b.0) <= 0.48
                    && bot[1] >= t[1] + 0.10
            })
            .collect();
        if tps.len() != 1 {
            return false;
        }
        let tp = tps[0];
        let tpb = nbox(tp);

        let rem: Vec<usize> = core_ids
            .iter()
            .copied()
            .filter(|&i| i != bar && i != tp)
            .collect();
        let lvs: Vec<usize> = rem
            .iter()
            .copied()
            .filter(|&i| {
                let (t, bot) = endpoints(i);
                let b = nbox(i);
                (0.12..=0.36).contains(&b.1)
                    && b.3 >= 0.88
                    && b.0 <= 0.28
                    && b.2 <= 0.62
                    && t[0] >= bot[0] - 0.06
            })
            .collect();
        let hzgs: Vec<usize> = rem
            .iter()
            .copied()
            .filter(|&i| {
                let b = nbox(i);
                (0.12..=0.36).contains(&b.1) && b.3 >= 0.82 && b.2 >= 0.70 && (b.2 - b.0) >= 0.25
            })
            .collect();
        if lvs.len() != 1 || hzgs.len() != 1 || lvs[0] == hzgs[0] {
            return false;
        }
        let (lv, hzg) = (lvs[0], hzgs[0]);
        let (lvb, hzgb) = (nbox(lv), nbox(hzg));
        if lvb.0 >= hzgb.0 + 0.08 || hzgb.2 <= lvb.2 + 0.08 {
            return false;
        }
        let mut top_min_x = f64::INFINITY;
        let mut top_max_x = f64::NEG_INFINITY;
        for &p in &cell[hzg].pts {
            let np = npt(p);
            if np[1] <= hzgb.1 + 0.16 {
                top_min_x = top_min_x.min(np[0]);
                top_max_x = top_max_x.max(np[0]);
            }
        }
        if !top_min_x.is_finite() || top_max_x - top_min_x < 0.20 {
            return false;
        }

        let mut r2: Vec<usize> = rem.into_iter().filter(|&i| i != lv && i != hzg).collect();
        if r2.len() != 2 {
            return false;
        }
        r2.sort_by(|&a, &b| {
            let ba = nbox(a);
            let bb = nbox(b);
            (0.5 * (ba.1 + ba.3)).total_cmp(&(0.5 * (bb.1 + bb.3)))
        });
        let (d1, d2) = (r2[0], r2[1]);
        let (d1b, d2b) = (nbox(d1), nbox(d2));
        let d1_cy = 0.5 * (d1b.1 + d1b.3);
        let d2_cy = 0.5 * (d2b.1 + d2b.3);
        let bar_cy = 0.5 * (bb.1 + bb.3);
        for db in [d1b, d2b] {
            if (db.3 - db.1) > 0.26
                || (db.2 - db.0) > 0.36
                || db.0 < lvb.0 + 0.06
                || db.2 > hzgb.2 - 0.04
            {
                return false;
            }
        }
        if !(tpb.3 - 0.04..=bar_cy - 0.06).contains(&d1_cy)
            || !(bar_cy + 0.08..=lvb.3.min(hzgb.3) + 0.04).contains(&d2_cy)
        {
            return false;
        }
        let mut expected_core = vec![tp, lv, hzg, d1, bar, d2];

        if verify_stub_slot {
            if let Some(&st_id) = stub_ids.first() {
                let sb = &cell[st_id];
                let sc = [0.5 * (sb.left + sb.right), 0.5 * (sb.top + sb.bottom)];
                // AABB clamping matching `route.rs::insert_stub_after_nearest_core`.
                let dist2 = |ci: usize| {
                    let cb = &cell[ci];
                    let px = sc[0].clamp(cb.left, cb.right);
                    let py = sc[1].clamp(cb.top, cb.bottom);
                    (sc[0] - px).powi(2) + (sc[1] - py).powi(2)
                };
                let best_pos = expected_core
                    .iter()
                    .enumerate()
                    .min_by(|(_, a), (_, b)| dist2(**a).total_cmp(&dist2(**b)))
                    .map(|(idx, _)| idx)
                    .unwrap();
                expected_core.insert(best_pos + 1, st_id);
            }
            expected_core == (0..cell.len()).collect::<Vec<usize>>()
        } else {
            true
        }
    };

    // Exact 72-char batch shared with compare_corpus_r37.py & render_r37.py (POS=15, NEG=57).
    let targets: Vec<char> =
        "舟船航般盘舰舱艇舶舵搬磐舢舷舻丹月用同周冈网肉内再而角身自白百首面目日口田且具直真县甘其耳门间问母每海敏悔毒册央冉串车轮石骨鱼鸟乌服朋胜胖脱脑脚"
            .chars()
            .collect();
    assert_eq!(targets.len(), 72);
    let batch_text = targets
        .iter()
        .map(|c| c.to_string())
        .collect::<Vec<_>>()
        .join("\n---\n");

    let p64 = run_pages(batch_text.clone(), 64.0, 7, false);
    let p80 = run_pages(batch_text.clone(), 80.0, 7, false);
    let p64m = run_pages(batch_text.clone(), 64.0, 7, true);
    let p80m = run_pages(batch_text, 80.0, 7, true);

    let check_pos = |label: &str, pages: &[Vec<Vec<[f64; 2]>>], c: char| {
        let st = &pages[targets.iter().position(|&x| x == c).unwrap()];
        assert!(
            st.len() >= 6 && check_zhou_subcell(&st[0..6], false, true),
            "{c} ({label}) 0..6 must match Rule 0a-21 canonical order"
        );
    };

    check_pos("64px", &p64, '舱');
    for c in ['舟', '船', '航', '般'] {
        check_pos("80px", &p80, c);
    }
    check_pos("64px, m14", &p64m, '船');
    for c in ['舟', '航', '舢'] {
        check_pos("80px, m14", &p80m, c);
    }

    let negs: Vec<char> =
        "丹月用同周冈网肉内再而角身自白百首面目日口田且具直真县甘其耳门间问母每海敏悔毒册央冉串车轮石骨鱼鸟乌服朋胜胖脱脑脚"
            .chars()
            .collect();
    assert_eq!(negs.len(), 57);
    for (label, pages) in [
        ("64px", &p64),
        ("80px", &p80),
        ("64px, m14", &p64m),
        ("80px, m14", &p80m),
    ] {
        for neg in &negs {
            let st = &pages[targets.iter().position(|x| x == neg).unwrap()];
            for win_len in 6..=7 {
                for w in st.windows(win_len) {
                    assert!(
                        !check_zhou_subcell(w, true, false),
                        "{neg} ({label}) negative window(len={win_len}) matched Rule 0a-21"
                    );
                }
            }
        }
    }
}

#[test]
fn rule_0a22_yue_compounds_real_font_order() {
    use handwriting_core::writerstudio::{Compensation, Mode, Options, generate};
    use handwriting_core::{
        Cancellation, FontBook, LayoutStyle, Limits, Parameters, RenderRequest,
    };
    use serde_json::Value;
    use std::path::Path;

    let font_path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/font_assets/霞鹜文楷.ttf");
    let font_bytes = std::fs::read(&font_path).expect("bundled LXGW WenKai font");
    let fonts = FontBook::new(&font_bytes, &[]).expect("load FontBook");

    let run_pages =
        |text: String, font_size: f32, seed: u64, margin_14mm: bool| -> Vec<Vec<Vec<[f64; 2]>>> {
            let params = if margin_14mm {
                let scale = 1036.0f32 / 1000.0;
                Parameters {
                    width: Some(1036),
                    height: Some(420),
                    font_size: font_size * scale,
                    line_spacing: (font_size * 1.9).round() * scale,
                    left_margin: 98.0,
                    right_margin: 98.0,
                    top_margin: 98.0,
                    bottom_margin: 98.0,
                    layout_style: LayoutStyle::Homework,
                    strikethrough_probability: 0.0,
                    seed,
                    preview: false,
                    ..Parameters::default()
                }
            } else {
                Parameters {
                    width: Some(1000),
                    height: Some(405),
                    font_size,
                    line_spacing: (font_size * 1.9).round(),
                    layout_style: LayoutStyle::Homework,
                    strikethrough_probability: 0.0,
                    seed,
                    preview: false,
                    ..Parameters::default()
                }
            };
            let options = Options {
                width_mm: 148.0,
                pen_mm: 0.35,
                compensation: Compensation::Off,
                mode: Mode::Hybrid,
                dot_dab: false,
                page: None,
            };
            let req = RenderRequest {
                text,
                params,
                fonts: fonts.clone(),
                limits: Limits::default(),
                background: None,
                extra_backgrounds: Vec::new(),
            };
            let book = generate(&req, options, &Cancellation::default(), |_| Ok(())).unwrap();
            let mut buf = Vec::new();
            book.write_plotter_json(&mut buf, &Cancellation::default())
                .unwrap();
            let json: Value = serde_json::from_slice(&buf).unwrap();
            json["pages"]
                .as_array()
                .unwrap()
                .iter()
                .map(|pg| {
                    let mut out = Vec::new();
                    for blk in pg["blocks"].as_array().unwrap() {
                        for st in blk["strokes"].as_array().unwrap() {
                            if st["kind"].as_str() == Some("extra") {
                                continue;
                            }
                            let pts: Vec<[f64; 2]> = st["pts"]
                                .as_array()
                                .unwrap()
                                .iter()
                                .map(|p| [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()])
                                .collect();
                            if pts.len() >= 2 {
                                out.push(pts);
                            }
                        }
                    }
                    out
                })
                .collect()
        };

    // Mirrors `route.rs` `groups()` 0.205 mm endpoint chaining and `Rule 0a-22` 1:1.
    // Note: `.plotter.json` coordinates already use top-down `y`.
    let check_yue_subcell =
        |sub: &[Vec<[f64; 2]>], allow_stub: bool, verify_stub_slot: bool| -> bool {
            let n = sub.len();
            if !(4..=6).contains(&n) {
                return false;
            }
            let mut parent: Vec<usize> = (0..n).collect();
            let find = |parent: &mut [usize], mut x: usize| -> usize {
                while parent[x] != x {
                    parent[x] = parent[parent[x]];
                    x = parent[x];
                }
                x
            };
            let tol2 = 0.205f64 * 0.205;
            for (i, si) in sub.iter().enumerate() {
                let ei = [si[0], *si.last().unwrap()];
                for (j, sj) in sub.iter().enumerate().skip(i + 1) {
                    let ej = [sj[0], *sj.last().unwrap()];
                    let connected = ei.iter().any(|p| {
                        ej.iter().any(|q| {
                            let dx = p[0] - q[0];
                            let dy = p[1] - q[1];
                            dx * dx + dy * dy <= tol2
                        })
                    });
                    if connected {
                        let ri = find(&mut parent, i);
                        let rj = find(&mut parent, j);
                        if ri != rj {
                            parent[rj] = ri;
                        }
                    }
                }
            }
            struct GroupEntry {
                left: f64,
                top: f64,
                right: f64,
                bottom: f64,
                p0: [f64; 2],
                p1: [f64; 2],
                pts: Vec<[f64; 2]>,
            }
            let mut group_order: Vec<usize> = Vec::new();
            let mut group_members: Vec<Vec<usize>> = Vec::new();
            for i in 0..n {
                let r = find(&mut parent, i);
                if let Some(pos) = group_order.iter().position(|&x| x == r) {
                    group_members[pos].push(i);
                } else {
                    group_order.push(r);
                    group_members.push(vec![i]);
                }
            }
            let cell: Vec<GroupEntry> = group_members
                .into_iter()
                .map(|idxs| {
                    let mut left = f64::INFINITY;
                    let mut top = f64::INFINITY;
                    let mut right = f64::NEG_INFINITY;
                    let mut bottom = f64::NEG_INFINITY;
                    let mut pts = Vec::new();
                    for &idx in &idxs {
                        for &p in &sub[idx] {
                            left = left.min(p[0]);
                            top = top.min(p[1]);
                            right = right.max(p[0]);
                            bottom = bottom.max(p[1]);
                            pts.push(p);
                        }
                    }
                    GroupEntry {
                        left,
                        top,
                        right,
                        bottom,
                        p0: sub[idxs[0]][0],
                        p1: *sub[*idxs.last().unwrap()].last().unwrap(),
                        pts,
                    }
                })
                .collect();
            if !(4..=5).contains(&cell.len()) {
                return false;
            }
            let c_left = cell.iter().map(|b| b.left).fold(f64::INFINITY, f64::min);
            let c_top = cell.iter().map(|b| b.top).fold(f64::INFINITY, f64::min);
            let c_right = cell
                .iter()
                .map(|b| b.right)
                .fold(f64::NEG_INFINITY, f64::max);
            let c_bottom = cell
                .iter()
                .map(|b| b.bottom)
                .fold(f64::NEG_INFINITY, f64::max);
            let cw = c_right - c_left;
            let ch = c_bottom - c_top;
            if cw < 1.4 || ch < 2.4 || ch < 1.24 * cw {
                return false;
            }
            let mut stub_ids = Vec::new();
            let mut core_ids = Vec::new();
            for (i, b) in cell.iter().enumerate() {
                if (b.right - b.left) <= 0.14 * cw && (b.bottom - b.top) <= 0.07 * ch {
                    stub_ids.push(i);
                } else {
                    core_ids.push(i);
                }
            }
            if (!allow_stub && !stub_ids.is_empty()) || stub_ids.len() > 1 || core_ids.len() != 4 {
                return false;
            }
            if let Some(&si) = stub_ids.first() {
                let sb = &cell[si];
                let adj = core_ids.iter().any(|&ci| {
                    let cb = &cell[ci];
                    sb.left <= cb.right + 0.10 * cw
                        && sb.right >= cb.left - 0.10 * cw
                        && sb.top <= cb.bottom + 0.10 * ch
                        && sb.bottom >= cb.top - 0.10 * ch
                });
                if !adj {
                    return false;
                }
            }

            let nbox = |i: usize| -> (f64, f64, f64, f64) {
                let b = &cell[i];
                (
                    (b.left - c_left) / cw,
                    (b.top - c_top) / ch,
                    (b.right - c_left) / cw,
                    (b.bottom - c_top) / ch,
                )
            };
            let npt = |p: [f64; 2]| -> [f64; 2] { [(p[0] - c_left) / cw, (p[1] - c_top) / ch] };
            let endpoints = |i: usize| -> ([f64; 2], [f64; 2]) {
                let p0 = npt(cell[i].p0);
                let p1 = npt(cell[i].p1);
                if p0[1] <= p1[1] { (p0, p1) } else { (p1, p0) }
            };

            let lvs: Vec<usize> = core_ids
                .iter()
                .copied()
                .filter(|&i| {
                    let (t, bot) = endpoints(i);
                    let b = nbox(i);
                    b.1 <= 0.12
                        && b.3 >= 0.86
                        && b.0 <= 0.08
                        && (0.18..=0.56).contains(&(b.2 - b.0))
                        && bot[1] >= t[1] + 0.72
                        && t[0] >= bot[0] + 0.14
                })
                .collect();
            if lvs.len() != 1 {
                return false;
            }
            let lv = lvs[0];
            let lvb = nbox(lv);

            let rem: Vec<usize> = core_ids.iter().copied().filter(|&i| i != lv).collect();
            let hzgs: Vec<usize> = rem
                .iter()
                .copied()
                .filter(|&i| {
                    let b = nbox(i);
                    if b.0 < lvb.0 + 0.12
                        || b.1 > 0.14
                        || b.3 < 0.86
                        || b.2 < 0.88
                        || (b.2 - b.0) < 0.34
                    {
                        return false;
                    }
                    let mut top_min_x = f64::INFINITY;
                    let mut top_max_x = f64::NEG_INFINITY;
                    let mut rw_min_y = f64::INFINITY;
                    let mut rw_max_y = f64::NEG_INFINITY;
                    let mut bot_min_x = f64::INFINITY;
                    for &p in &cell[i].pts {
                        let np = npt(p);
                        if np[1] <= b.1 + 0.14 {
                            top_min_x = top_min_x.min(np[0]);
                            top_max_x = top_max_x.max(np[0]);
                        }
                        if np[0] >= b.2 - 0.22 {
                            rw_min_y = rw_min_y.min(np[1]);
                            rw_max_y = rw_max_y.max(np[1]);
                        }
                        if np[1] >= b.3 - 0.10 {
                            bot_min_x = bot_min_x.min(np[0]);
                        }
                    }
                    top_min_x.is_finite()
                        && top_max_x - top_min_x >= 0.26
                        && rw_min_y.is_finite()
                        && rw_max_y - rw_min_y >= 0.65
                        && bot_min_x.is_finite()
                        && bot_min_x >= 0.34
                })
                .collect();
            if hzgs.len() != 1 {
                return false;
            }
            let hzg = hzgs[0];
            let hzgb = nbox(hzg);

            let mut rungs: Vec<usize> = rem.into_iter().filter(|&i| i != hzg).collect();
            if rungs.len() != 2 {
                return false;
            }
            rungs.sort_by(|&a, &b| {
                let ba = nbox(a);
                let bb = nbox(b);
                (0.5 * (ba.1 + ba.3)).total_cmp(&(0.5 * (bb.1 + bb.3)))
            });
            let (ih1, ih2) = (rungs[0], rungs[1]);
            let (b1, b2) = (nbox(ih1), nbox(ih2));
            for (idx, b) in [(ih1, b1), (ih2, b2)] {
                let p0 = npt(cell[idx].p0);
                let p1 = npt(cell[idx].p1);
                let dx = (p1[0] - p0[0]).abs();
                let dy = (p1[1] - p0[1]).abs();
                if (b.3 - b.1) > 0.11
                    || !(0.24..=0.78).contains(&(b.2 - b.0))
                    || dx < 0.22
                    || dy > 0.26 * dx
                    || b.0 < lvb.0 + 0.12
                    || b.2 > hzgb.2 - 0.03
                {
                    return false;
                }
            }
            let c1 = 0.5 * (b1.1 + b1.3);
            let c2 = 0.5 * (b2.1 + b2.3);
            if !(0.20..=0.42).contains(&c1) || !(0.45..=0.68).contains(&c2) || c2 < c1 + 0.16 {
                return false;
            }
            let mut expected_core = vec![lv, hzg, ih1, ih2];

            if verify_stub_slot {
                if let Some(&st_id) = stub_ids.first() {
                    let sb = &cell[st_id];
                    let sc = [0.5 * (sb.left + sb.right), 0.5 * (sb.top + sb.bottom)];
                    // AABB clamping matching `route.rs::insert_stub_after_nearest_core`.
                    let dist2 = |ci: usize| {
                        let cb = &cell[ci];
                        let px = sc[0].clamp(cb.left, cb.right);
                        let py = sc[1].clamp(cb.top, cb.bottom);
                        (sc[0] - px).powi(2) + (sc[1] - py).powi(2)
                    };
                    let best_pos = expected_core
                        .iter()
                        .enumerate()
                        .min_by(|(_, a), (_, b)| dist2(**a).total_cmp(&dist2(**b)))
                        .map(|(idx, _)| idx)
                        .unwrap();
                    expected_core.insert(best_pos + 1, st_id);
                }
                expected_core == (0..cell.len()).collect::<Vec<usize>>()
            } else {
                true
            }
        };

    // Exact 96-char batch shared with compare_corpus_r38.py & render_r38.py (POS=36, NEG=60).
    let targets: Vec<char> =
        "月肌肝肚肠胖胜胞胎胶脸腕腿脚腹腰朋服朗朝期胡脉脱脏脖脾腔明输随背肩胸脑胃丹用同周冈网肉内再而角身自白百首面目眼盯睡日口田且具直真县甘其耳门间问闻母每海册央冉串舟船航般车石贝见页立站章取矢知骨鱼"
            .chars()
            .collect();
    assert_eq!(targets.len(), 96);
    let batch_text = targets
        .iter()
        .map(|c| c.to_string())
        .collect::<Vec<_>>()
        .join("\n---\n");

    let p64 = run_pages(batch_text.clone(), 64.0, 7, false);
    let p80 = run_pages(batch_text.clone(), 80.0, 7, false);
    let p64m = run_pages(batch_text.clone(), 64.0, 7, true);
    let p80m = run_pages(batch_text, 80.0, 7, true);

    let check_pos = |label: &str,
                     pages: &[Vec<Vec<[f64; 2]>>],
                     c: char,
                     range: std::ops::Range<usize>,
                     allow_stub: bool| {
        let st = &pages[targets.iter().position(|&x| x == c).unwrap()];
        assert!(
            st.len() >= range.end && check_yue_subcell(&st[range.clone()], allow_stub, true),
            "{c} ({label}) {range:?} must match Rule 0a-22 canonical order"
        );
    };

    for (c, range, allow_stub) in [
        ('肝', 0..4, false),
        ('肚', 0..4, false),
        ('胶', 0..4, false),
        ('朋', 0..4, false),
        ('服', 0..4, false),
        ('朝', 8..12, false),
        ('期', 8..12, false),
        ('胡', 6..10, false),
        ('脱', 0..5, true),
        ('脏', 0..4, false),
        ('脾', 0..4, false),
        ('胸', 0..4, false),
        ('脑', 0..4, false),
    ] {
        check_pos("64px", &p64, c, range, allow_stub);
    }
    for (c, range, allow_stub) in [
        ('肌', 0..4, false),
        ('肚', 0..4, false),
        ('胶', 0..4, false),
        ('腿', 0..4, false),
        ('脚', 0..4, false),
        ('朋', 0..4, false),
        ('朋', 4..8, false),
        ('服', 0..4, false),
        ('朗', 7..11, false),
        ('期', 8..12, false),
        ('脖', 0..4, false),
        ('明', 4..8, false),
    ] {
        check_pos("80px", &p80, c, range, allow_stub);
    }
    for (c, range, allow_stub) in [
        ('月', 0..4, false),
        ('肚', 0..4, false),
        ('胎', 0..4, false),
        ('脸', 0..4, false),
        ('腿', 0..4, false),
        ('腰', 0..4, false),
        ('服', 0..4, false),
        ('朗', 6..10, false),
        ('期', 7..11, false),
        ('脉', 0..4, false),
        ('脱', 0..4, false),
        ('脾', 0..4, false),
        ('明', 5..9, false),
    ] {
        check_pos("64px, m14", &p64m, c, range, allow_stub);
    }
    for (c, range, allow_stub) in [
        ('肝', 0..4, false),
        ('肚', 0..4, false),
        ('胶', 0..4, false),
        ('腹', 0..4, false),
        ('腰', 0..4, false),
        ('朗', 8..12, false),
        ('期', 8..12, false),
        ('胡', 5..9, false),
        ('脉', 0..4, false),
        ('脾', 0..4, false),
        ('腔', 0..4, false),
        ('明', 5..9, false),
    ] {
        check_pos("80px, m14", &p80m, c, range, allow_stub);
    }

    let negs: Vec<char> =
        "丹用同周冈网肉内再而角身自白百首面目眼盯睡日口田且具直真县甘其耳门间问闻母每海册央冉串舟船航般车石贝见页立站章取矢知骨鱼"
            .chars()
            .collect();
    assert_eq!(negs.len(), 60);
    for (label, pages) in [
        ("64px", &p64),
        ("80px", &p80),
        ("64px, m14", &p64m),
        ("80px, m14", &p80m),
    ] {
        for neg in &negs {
            let st = &pages[targets.iter().position(|x| x == neg).unwrap()];
            for win_len in 4..=6 {
                for w in st.windows(win_len) {
                    assert!(
                        !check_yue_subcell(w, true, false),
                        "{neg} ({label}) negative window(len={win_len}) matched Rule 0a-22"
                    );
                }
            }
        }
    }
}

#[test]
fn rule_0a23_fei_compounds_real_font_order() {
    use handwriting_core::writerstudio::{Compensation, Mode, Options, generate};
    use handwriting_core::{
        Cancellation, FontBook, LayoutStyle, Limits, Parameters, RenderRequest,
    };
    use serde_json::Value;
    use std::path::Path;

    let font_path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/font_assets/霞鹜文楷.ttf");
    let font_bytes = std::fs::read(&font_path).expect("bundled LXGW WenKai font");
    let fonts = FontBook::new(&font_bytes, &[]).expect("load FontBook");

    let run_pages =
        |text: String, font_size: f32, seed: u64, margin_14mm: bool| -> Vec<Vec<Vec<[f64; 2]>>> {
            let params = if margin_14mm {
                let scale = 1036.0f32 / 1000.0;
                Parameters {
                    width: Some(1036),
                    height: Some(420),
                    font_size: font_size * scale,
                    line_spacing: (font_size * 1.9).round() * scale,
                    left_margin: 98.0,
                    right_margin: 98.0,
                    top_margin: 98.0,
                    bottom_margin: 98.0,
                    layout_style: LayoutStyle::Homework,
                    strikethrough_probability: 0.0,
                    seed,
                    preview: false,
                    ..Parameters::default()
                }
            } else {
                Parameters {
                    width: Some(1000),
                    height: Some(405),
                    font_size,
                    line_spacing: (font_size * 1.9).round(),
                    layout_style: LayoutStyle::Homework,
                    strikethrough_probability: 0.0,
                    seed,
                    preview: false,
                    ..Parameters::default()
                }
            };
            let options = Options {
                width_mm: 148.0,
                pen_mm: 0.35,
                compensation: Compensation::Off,
                mode: Mode::Hybrid,
                dot_dab: false,
                page: None,
            };
            let req = RenderRequest {
                text,
                params,
                fonts: fonts.clone(),
                limits: Limits::default(),
                background: None,
                extra_backgrounds: Vec::new(),
            };
            let book = generate(&req, options, &Cancellation::default(), |_| Ok(())).unwrap();
            let mut buf = Vec::new();
            book.write_plotter_json(&mut buf, &Cancellation::default())
                .unwrap();
            let json: Value = serde_json::from_slice(&buf).unwrap();
            json["pages"]
                .as_array()
                .unwrap()
                .iter()
                .map(|pg| {
                    let mut out = Vec::new();
                    for blk in pg["blocks"].as_array().unwrap() {
                        for st in blk["strokes"].as_array().unwrap() {
                            if st["kind"].as_str() == Some("extra") {
                                continue;
                            }
                            let pts: Vec<[f64; 2]> = st["pts"]
                                .as_array()
                                .unwrap()
                                .iter()
                                .map(|p| [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()])
                                .collect();
                            if pts.len() >= 2 {
                                out.push(pts);
                            }
                        }
                    }
                    out
                })
                .collect()
        };

    // Mirrors `route.rs` `groups()` 0.205 mm endpoint chaining and `Rule 0a-23` 1:1.
    // Note: `.plotter.json` coordinates already use top-down `y`.
    let check_fei_subcell = |sub: &[Vec<[f64; 2]>],
                             allow_stub: bool,
                             verify_stub_slot: bool|
     -> bool {
        let n = sub.len();
        if !(8..=10).contains(&n) {
            return false;
        }
        let mut parent: Vec<usize> = (0..n).collect();
        let find = |parent: &mut [usize], mut x: usize| -> usize {
            while parent[x] != x {
                parent[x] = parent[parent[x]];
                x = parent[x];
            }
            x
        };
        let tol2 = 0.205f64 * 0.205;
        for (i, si) in sub.iter().enumerate() {
            let ei = [si[0], *si.last().unwrap()];
            for (j, sj) in sub.iter().enumerate().skip(i + 1) {
                let ej = [sj[0], *sj.last().unwrap()];
                let connected = ei.iter().any(|p| {
                    ej.iter().any(|q| {
                        let dx = p[0] - q[0];
                        let dy = p[1] - q[1];
                        dx * dx + dy * dy <= tol2
                    })
                });
                if connected {
                    let ri = find(&mut parent, i);
                    let rj = find(&mut parent, j);
                    if ri != rj {
                        parent[rj] = ri;
                    }
                }
            }
        }
        struct GroupEntry {
            left: f64,
            top: f64,
            right: f64,
            bottom: f64,
            p0: [f64; 2],
            p1: [f64; 2],
        }
        let mut group_order: Vec<usize> = Vec::new();
        let mut group_members: Vec<Vec<usize>> = Vec::new();
        for i in 0..n {
            let r = find(&mut parent, i);
            if let Some(pos) = group_order.iter().position(|&x| x == r) {
                group_members[pos].push(i);
            } else {
                group_order.push(r);
                group_members.push(vec![i]);
            }
        }
        let cell: Vec<GroupEntry> = group_members
            .into_iter()
            .map(|idxs| {
                let mut left = f64::INFINITY;
                let mut top = f64::INFINITY;
                let mut right = f64::NEG_INFINITY;
                let mut bottom = f64::NEG_INFINITY;
                for &idx in &idxs {
                    for &p in &sub[idx] {
                        left = left.min(p[0]);
                        top = top.min(p[1]);
                        right = right.max(p[0]);
                        bottom = bottom.max(p[1]);
                    }
                }
                GroupEntry {
                    left,
                    top,
                    right,
                    bottom,
                    p0: sub[idxs[0]][0],
                    p1: *sub[*idxs.last().unwrap()].last().unwrap(),
                }
            })
            .collect();
        if !(8..=9).contains(&cell.len()) {
            return false;
        }
        let c_left = cell.iter().map(|b| b.left).fold(f64::INFINITY, f64::min);
        let c_top = cell.iter().map(|b| b.top).fold(f64::INFINITY, f64::min);
        let c_right = cell
            .iter()
            .map(|b| b.right)
            .fold(f64::NEG_INFINITY, f64::max);
        let c_bottom = cell
            .iter()
            .map(|b| b.bottom)
            .fold(f64::NEG_INFINITY, f64::max);
        let cw = c_right - c_left;
        let ch = c_bottom - c_top;
        if cw < 2.2 || ch < 2.2 || ch < 0.38 * cw || ch > 2.2 * cw {
            return false;
        }
        let mut stub_ids = Vec::new();
        let mut core_ids = Vec::new();
        for (i, b) in cell.iter().enumerate() {
            if (b.right - b.left) <= 0.10 * cw && (b.bottom - b.top) <= 0.08 * ch {
                stub_ids.push(i);
            } else {
                core_ids.push(i);
            }
        }
        if (!allow_stub && !stub_ids.is_empty()) || stub_ids.len() > 1 || core_ids.len() != 8 {
            return false;
        }
        if let Some(&si) = stub_ids.first() {
            let sb = &cell[si];
            let adj = core_ids.iter().any(|&ci| {
                let cb = &cell[ci];
                sb.left <= cb.right + 0.10 * cw
                    && sb.right >= cb.left - 0.10 * cw
                    && sb.top <= cb.bottom + 0.10 * ch
                    && sb.bottom >= cb.top - 0.10 * ch
            });
            if !adj {
                return false;
            }
        }

        let nbox = |i: usize| -> (f64, f64, f64, f64) {
            let b = &cell[i];
            (
                (b.left - c_left) / cw,
                (b.top - c_top) / ch,
                (b.right - c_left) / cw,
                (b.bottom - c_top) / ch,
            )
        };
        let npt = |p: [f64; 2]| -> [f64; 2] { [(p[0] - c_left) / cw, (p[1] - c_top) / ch] };
        let endpoints = |i: usize| -> ([f64; 2], [f64; 2]) {
            let p0 = npt(cell[i].p0);
            let p1 = npt(cell[i].p1);
            if p0[1] <= p1[1] { (p0, p1) } else { (p1, p0) }
        };

        let mut ls_cands = Vec::new();
        let mut rs_cands = Vec::new();
        for &i in &core_ids {
            let (t, bot) = endpoints(i);
            let b = nbox(i);
            if (b.3 - b.1) < 0.74 || bot[1] < t[1] + 0.68 {
                continue;
            }
            if (b.2 - b.0) <= 0.30
                && (0.22..=0.48).contains(&t[0])
                && (-0.10..=0.30).contains(&(t[0] - bot[0]))
            {
                ls_cands.push(i);
            }
            let cx = 0.5 * (b.0 + b.2);
            if (b.2 - b.0) <= 0.16 && (0.50..=0.78).contains(&cx) && (t[0] - bot[0]).abs() <= 0.12 {
                rs_cands.push(i);
            }
        }
        if ls_cands.len() != 1 || rs_cands.len() != 1 || ls_cands[0] == rs_cands[0] {
            return false;
        }
        let (ls, rs) = (ls_cands[0], rs_cands[0]);
        let (lsb, rsb) = (nbox(ls), nbox(rs));
        let ls_top_x = endpoints(ls).0[0];
        let rs_cx = 0.5 * (rsb.0 + rsb.2);
        if rs_cx - ls_top_x < 0.14 {
            return false;
        }

        let rem: Vec<usize> = core_ids
            .iter()
            .copied()
            .filter(|&i| i != ls && i != rs)
            .collect();
        let mut left_bars: Vec<usize> = rem
            .iter()
            .copied()
            .filter(|&i| {
                let b = nbox(i);
                b.0 <= 0.20 && b.2 >= lsb.0 - 0.10 && b.2 <= lsb.2 + 0.08
            })
            .collect();
        let mut right_bars: Vec<usize> = rem
            .iter()
            .copied()
            .filter(|&i| {
                let b = nbox(i);
                b.2 >= 0.80 && b.0 >= rsb.0 - 0.08 && b.0 <= rsb.2 + 0.10
            })
            .collect();
        if left_bars.len() != 3
            || right_bars.len() != 3
            || left_bars.iter().any(|x| right_bars.contains(x))
        {
            return false;
        }
        for side_bars in [&mut left_bars, &mut right_bars] {
            for &idx in side_bars.iter() {
                let b = nbox(idx);
                let p0 = npt(cell[idx].p0);
                let p1 = npt(cell[idx].p1);
                let dx = (p1[0] - p0[0]).abs();
                let dy = (p1[1] - p0[1]).abs();
                if (b.3 - b.1) > 0.16 || dx < 0.14 || dy > 0.34 * dx {
                    return false;
                }
            }
            side_bars.sort_by(|&a, &b| {
                let ba = nbox(a);
                let bb = nbox(b);
                (0.5 * (ba.1 + ba.3)).total_cmp(&(0.5 * (bb.1 + bb.3)))
            });
            let y0 = 0.5 * (nbox(side_bars[0]).1 + nbox(side_bars[0]).3);
            let y1 = 0.5 * (nbox(side_bars[1]).1 + nbox(side_bars[1]).3);
            let y2 = 0.5 * (nbox(side_bars[2]).1 + nbox(side_bars[2]).3);
            if y0 > 0.44 || y1 - y0 < 0.11 || y2 - y1 < 0.11 || y2 < 0.54 {
                return false;
            }
        }
        let mut expected_core = vec![
            ls,
            left_bars[0],
            left_bars[1],
            left_bars[2],
            rs,
            right_bars[0],
            right_bars[1],
            right_bars[2],
        ];

        if verify_stub_slot {
            if let Some(&st_id) = stub_ids.first() {
                let sb = &cell[st_id];
                let sc = [0.5 * (sb.left + sb.right), 0.5 * (sb.top + sb.bottom)];
                // AABB clamping matching `route.rs::insert_stub_after_nearest_core`.
                let dist2 = |ci: usize| {
                    let cb = &cell[ci];
                    let px = sc[0].clamp(cb.left, cb.right);
                    let py = sc[1].clamp(cb.top, cb.bottom);
                    (sc[0] - px).powi(2) + (sc[1] - py).powi(2)
                };
                let best_pos = expected_core
                    .iter()
                    .enumerate()
                    .min_by(|(_, a), (_, b)| dist2(**a).total_cmp(&dist2(**b)))
                    .map(|(idx, _)| idx)
                    .unwrap();
                expected_core.insert(best_pos + 1, st_id);
            }
            expected_core == (0..cell.len()).collect::<Vec<usize>>()
        } else {
            true
        }
    };

    // Exact 99-char batch shared with compare_corpus_r39.py & render_r39.py (POS=19, NEG=80).
    let targets: Vec<char> =
        "非排罪靠悲辈匪菲啡徘诽绯扉斐韭靡翡蜚霏王丰土工干开井川州书片升业亚北比兆耳聪取目眼日月朋服丹用同周肉册巨臣世甘其具直真三山出申田由甲舟船车轮牛生手毛矢知立章木林禾米水火心羽翼习门间问闻石贝页虫马长斤"
            .chars()
            .collect();
    assert_eq!(targets.len(), 99);
    let batch_text = targets
        .iter()
        .map(|c| c.to_string())
        .collect::<Vec<_>>()
        .join("\n---\n");

    let p64 = run_pages(batch_text.clone(), 64.0, 7, false);
    let p80 = run_pages(batch_text.clone(), 80.0, 7, false);
    let p64m = run_pages(batch_text.clone(), 64.0, 7, true);
    let p80m = run_pages(batch_text, 80.0, 7, true);

    let check_pos =
        |label: &str, pages: &[Vec<Vec<[f64; 2]>>], c: char, range: std::ops::Range<usize>| {
            let st = &pages[targets.iter().position(|&x| x == c).unwrap()];
            assert!(
                st.len() >= range.end && check_fei_subcell(&st[range.clone()], false, true),
                "{c} ({label}) {range:?} must match Rule 0a-23 canonical order"
            );
        };

    // 100% coverage of all 17 changed positive subcells across the 4 configs.
    for (c, range) in [('匪', 1..9), ('菲', 4..12), ('韭', 0..8), ('靡', 12..20)] {
        check_pos("64px", &p64, c, range);
    }
    for (c, range) in [('非', 0..8), ('罪', 4..12), ('匪', 1..9), ('韭', 0..8)] {
        check_pos("80px", &p80, c, range);
    }
    for (c, range) in [('非', 0..8), ('排', 4..12), ('匪', 2..10), ('韭', 0..8)] {
        check_pos("64px, m14", &p64m, c, range);
    }
    for (c, range) in [
        ('非', 0..8),
        ('罪', 5..13),
        ('匪', 3..11),
        ('韭', 0..8),
        ('靡', 12..20),
    ] {
        check_pos("80px, m14", &p80m, c, range);
    }

    let negs: Vec<char> =
        "王丰土工干开井川州书片升业亚北比兆耳聪取目眼日月朋服丹用同周肉册巨臣世甘其具直真三山出申田由甲舟船车轮牛生手毛矢知立章木林禾米水火心羽翼习门间问闻石贝页虫马长斤"
            .chars()
            .collect();
    assert_eq!(negs.len(), 80);
    for (label, pages) in [
        ("64px", &p64),
        ("80px", &p80),
        ("64px, m14", &p64m),
        ("80px, m14", &p80m),
    ] {
        for neg in &negs {
            let st = &pages[targets.iter().position(|x| x == neg).unwrap()];
            for win_len in 8..=10 {
                for w in st.windows(win_len) {
                    assert!(
                        !check_fei_subcell(w, true, false),
                        "{neg} ({label}) negative window(len={win_len}) matched Rule 0a-23"
                    );
                }
            }
        }
    }
}

#[test]
fn rule_0a24_mu_compounds_real_font_order() {
    use handwriting_core::writerstudio::{Compensation, Mode, Options, generate};
    use handwriting_core::{
        Cancellation, FontBook, LayoutStyle, Limits, Parameters, RenderRequest,
    };
    use serde_json::Value;
    use std::path::Path;

    let font_path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/font_assets/霞鹜文楷.ttf");
    let font_bytes = std::fs::read(&font_path).expect("bundled LXGW WenKai font");
    let fonts = FontBook::new(&font_bytes, &[]).expect("load FontBook");

    let run_pages =
        |text: String, font_size: f32, seed: u64, margin_14mm: bool| -> Vec<Vec<Vec<[f64; 2]>>> {
            let params = if margin_14mm {
                let scale = 1036.0f32 / 1000.0;
                Parameters {
                    width: Some(1036),
                    height: Some(420),
                    font_size: font_size * scale,
                    line_spacing: (font_size * 1.9).round() * scale,
                    left_margin: 98.0,
                    right_margin: 98.0,
                    top_margin: 98.0,
                    bottom_margin: 98.0,
                    layout_style: LayoutStyle::Homework,
                    strikethrough_probability: 0.0,
                    seed,
                    preview: false,
                    ..Parameters::default()
                }
            } else {
                Parameters {
                    width: Some(1000),
                    height: Some(405),
                    font_size,
                    line_spacing: (font_size * 1.9).round(),
                    layout_style: LayoutStyle::Homework,
                    strikethrough_probability: 0.0,
                    seed,
                    preview: false,
                    ..Parameters::default()
                }
            };
            let options = Options {
                width_mm: 148.0,
                pen_mm: 0.35,
                compensation: Compensation::Off,
                mode: Mode::Hybrid,
                dot_dab: false,
                page: None,
            };
            let req = RenderRequest {
                text,
                params,
                fonts: fonts.clone(),
                limits: Limits::default(),
                background: None,
                extra_backgrounds: Vec::new(),
            };
            let book = generate(&req, options, &Cancellation::default(), |_| Ok(())).unwrap();
            let mut buf = Vec::new();
            book.write_plotter_json(&mut buf, &Cancellation::default())
                .unwrap();
            let json: Value = serde_json::from_slice(&buf).unwrap();
            json["pages"]
                .as_array()
                .unwrap()
                .iter()
                .map(|pg| {
                    let mut out = Vec::new();
                    for blk in pg["blocks"].as_array().unwrap() {
                        for st in blk["strokes"].as_array().unwrap() {
                            if st["kind"].as_str() == Some("extra") {
                                continue;
                            }
                            let pts: Vec<[f64; 2]> = st["pts"]
                                .as_array()
                                .unwrap()
                                .iter()
                                .map(|p| [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()])
                                .collect();
                            if pts.len() >= 2 {
                                out.push(pts);
                            }
                        }
                    }
                    out
                })
                .collect()
        };

    struct BBox {
        idxs: Vec<usize>,
        left: f64,
        top: f64,
        right: f64,
        bottom: f64,
        p0: [f64; 2],
        p1: [f64; 2],
    }

    let uf_batches = |sub: &[Vec<[f64; 2]>]| -> Vec<BBox> {
        let n = sub.len();
        let mut parent: Vec<usize> = (0..n).collect();
        let find = |parent: &mut [usize], mut x: usize| {
            while parent[x] != x {
                parent[x] = parent[parent[x]];
                x = parent[x];
            }
            x
        };
        for i in 0..n {
            for j in (i + 1)..n {
                let mut touch = false;
                for pa in [sub[i][0], *sub[i].last().unwrap()] {
                    for pb in [sub[j][0], *sub[j].last().unwrap()] {
                        if (pa[0] - pb[0]).powi(2) + (pa[1] - pb[1]).powi(2) <= 0.205_f64.powi(2) {
                            touch = true;
                        }
                    }
                }
                if touch {
                    let ra = find(&mut parent, i);
                    let rb = find(&mut parent, j);
                    if ra != rb {
                        parent[ra.max(rb)] = ra.min(rb);
                    }
                }
            }
        }
        let mut groups: Vec<Vec<usize>> = vec![Vec::new(); n];
        for i in 0..n {
            let r = find(&mut parent, i);
            groups[r].push(i);
        }
        let mut bs: Vec<BBox> = groups
            .into_iter()
            .filter(|g| !g.is_empty())
            .map(|idxs| {
                let mut l = f64::INFINITY;
                let mut t = f64::INFINITY;
                let mut r = f64::NEG_INFINITY;
                let mut b = f64::NEG_INFINITY;
                for &k in &idxs {
                    for p in &sub[k] {
                        l = l.min(p[0]);
                        t = t.min(p[1]);
                        r = r.max(p[0]);
                        b = b.max(p[1]);
                    }
                }
                BBox {
                    p0: sub[idxs[0]][0],
                    p1: *sub[*idxs.last().unwrap()].last().unwrap(),
                    idxs,
                    left: l,
                    top: t,
                    right: r,
                    bottom: b,
                }
            })
            .collect();
        bs.sort_by_key(|b| b.idxs[0]);
        bs
    };

    let verify_stub_slot = |bs: &[BBox], cores: &[usize], st: usize| -> bool {
        let sb = &bs[st];
        let sx = 0.5 * (sb.left + sb.right);
        let sy = 0.5 * (sb.top + sb.bottom);
        let best_pos = cores
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| {
                let d2 = |ci: usize| {
                    let cb = &bs[ci];
                    let px = sx.clamp(cb.left, cb.right);
                    let py = sy.clamp(cb.top, cb.bottom);
                    (sx - px).powi(2) + (sy - py).powi(2)
                };
                d2(**a).total_cmp(&d2(**b))
            })
            .map(|(pos, _)| pos)
            .unwrap();
        let mut exp = cores.to_vec();
        exp.insert(best_pos + 1, st);
        exp == (0..bs.len()).collect::<Vec<_>>()
    };

    let check_mu_subcell = |sub: &[Vec<[f64; 2]>], match_only: bool, allow_stub: bool| -> bool {
        let bs = uf_batches(sub);
        if !(4..=7).contains(&bs.len()) {
            return false;
        }
        let cl = bs.iter().map(|b| b.left).fold(f64::INFINITY, f64::min);
        let ct = bs.iter().map(|b| b.top).fold(f64::INFINITY, f64::min);
        let cr = bs.iter().map(|b| b.right).fold(f64::NEG_INFINITY, f64::max);
        let cb = bs
            .iter()
            .map(|b| b.bottom)
            .fold(f64::NEG_INFINITY, f64::max);
        let cw = cr - cl;
        let ch = cb - ct;
        if cw < 1.4 || ch < 2.2 || ch < 0.95 * cw {
            return false;
        }
        let mut stubs = Vec::new();
        let mut cores = Vec::new();
        for (i, b) in bs.iter().enumerate() {
            if (b.right - b.left) <= 0.22 * cw && (b.bottom - b.top) <= 0.09 * ch {
                stubs.push(i);
            } else {
                cores.push(i);
            }
        }
        if (!allow_stub && !stubs.is_empty()) || stubs.len() > 1 || !(4..=6).contains(&cores.len())
        {
            return false;
        }
        if let Some(&st) = stubs.first() {
            let sb = &bs[st];
            let adj = cores.iter().any(|&ci| {
                let cb = &bs[ci];
                sb.left <= cb.right + 0.12 * cw
                    && sb.right >= cb.left - 0.12 * cw
                    && sb.top <= cb.bottom + 0.10 * ch
                    && sb.bottom >= cb.top - 0.10 * ch
            });
            if !adj {
                return false;
            }
        }
        let nbox = |i: usize| -> (f64, f64, f64, f64) {
            let b = &bs[i];
            (
                (b.left - cl) / cw,
                (b.top - ct) / ch,
                (b.right - cl) / cw,
                (b.bottom - ct) / ch,
            )
        };
        let npt = |p: [f64; 2]| -> [f64; 2] { [(p[0] - cl) / cw, (p[1] - ct) / ch] };
        let endpoints = |i: usize| -> ([f64; 2], [f64; 2]) {
            let p0 = npt(bs[i].p0);
            let p1 = npt(bs[i].p1);
            if p0[1] <= p1[1] { (p0, p1) } else { (p1, p0) }
        };
        let check_two_rungs =
            |rungs: &[usize], x_lo: f64, x_hi: f64| -> Option<(usize, usize, f64)> {
                if rungs.len() != 2 {
                    return None;
                }
                for &idx in rungs {
                    let b = nbox(idx);
                    let p0 = npt(bs[idx].p0);
                    let p1 = npt(bs[idx].p1);
                    let dx = (p1[0] - p0[0]).abs();
                    let dy = (p1[1] - p0[1]).abs();
                    if (b.3 - b.1) > 0.15 || dx < 0.24 || dy > 0.30 * dx {
                        return None;
                    }
                }
                let mut s = [rungs[0], rungs[1]];
                s.sort_by(|&a, &b| {
                    let ba = nbox(a);
                    let bb = nbox(b);
                    (0.5 * (ba.1 + ba.3)).total_cmp(&(0.5 * (bb.1 + bb.3)))
                });
                let (ih1, ih2) = (s[0], s[1]);
                let (b1, b2) = (nbox(ih1), nbox(ih2));
                let c1 = 0.5 * (b1.1 + b1.3);
                let c2 = 0.5 * (b2.1 + b2.3);
                if !(0.18..=0.48).contains(&c1) || !(0.40..=0.76).contains(&c2) || c2 < c1 + 0.12 {
                    return None;
                }
                let w_box = (x_hi - x_lo).max(0.25);
                for b in [b1, b2] {
                    if b.0 < x_lo - 0.10 || b.2 > x_hi + 0.10 || (b.2 - b.0) < 0.30 * w_box {
                        return None;
                    }
                }
                Some((ih1, ih2, c2))
            };
        let check_three_bars =
            |mut bars: Vec<usize>, x_lo: f64, x_hi: f64| -> Option<(usize, usize, usize)> {
                if bars.len() != 3 {
                    return None;
                }
                bars.sort_by(|&a, &b| {
                    let ba = nbox(a);
                    let bb = nbox(b);
                    (0.5 * (ba.1 + ba.3)).total_cmp(&(0.5 * (bb.1 + bb.3)))
                });
                let (ih1, ih2, c2) = check_two_rungs(&bars[..2], x_lo, x_hi)?;
                let bot = bars[2];
                let bb = nbox(bot);
                let p0 = npt(bs[bot].p0);
                let p1 = npt(bs[bot].p1);
                let dx = (p1[0] - p0[0]).abs();
                let dy = (p1[1] - p0[1]).abs();
                let c3 = 0.5 * (bb.1 + bb.3);
                if !(0.72..=1.00).contains(&c3) || bb.3 < 0.75 || c3 < c2 + 0.12 || dx < 0.24 {
                    return None;
                }
                let w_box = (x_hi - x_lo).max(0.25);
                let in_box = (bb.3 - bb.1) <= 0.15
                    && dy <= 0.30 * dx
                    && bb.0 >= x_lo - 0.14
                    && bb.2 <= x_hi + 0.22
                    && (bb.2 - bb.0) >= 0.35 * w_box;
                let wide_qie = (bb.3 - bb.1) <= 0.28
                    && dy <= 0.42 * dx
                    && bb.0 <= 0.08
                    && bb.2 >= 0.88
                    && x_lo >= 0.05
                    && x_hi <= 0.95;
                (in_box || wide_qie).then_some((ih1, ih2, bot))
            };

        let mut seq: Option<Vec<usize>> = None;
        if cores.len() == 5 {
            let lvs: Vec<usize> = cores
                .iter()
                .copied()
                .filter(|&i| {
                    let (t, botp) = endpoints(i);
                    let b = nbox(i);
                    b.1 <= 0.22
                        && b.3 >= 0.78
                        && b.0 <= 0.34
                        && (b.2 - b.0) <= 0.32
                        && botp[1] >= t[1] + 0.62
                        && (t[0] - botp[0]).abs() <= 0.20
                })
                .collect();
            if lvs.len() == 1 {
                let lv = lvs[0];
                let lvb = nbox(lv);
                let rem: Vec<usize> = cores.iter().copied().filter(|&i| i != lv).collect();
                let hzs: Vec<usize> = rem
                    .iter()
                    .copied()
                    .filter(|&i| {
                        let b = nbox(i);
                        if b.0 < lvb.0 - 0.20
                            || b.0 > lvb.2 + 0.22
                            || b.1 > 0.16
                            || b.2 < 0.66
                            || b.3 < 0.68
                            || (b.2 - b.0) < 0.36
                        {
                            return false;
                        }
                        let mut top_min_x = f64::INFINITY;
                        let mut top_max_x = f64::NEG_INFINITY;
                        let mut rw_min_y = f64::INFINITY;
                        let mut rw_max_y = f64::NEG_INFINITY;
                        let mut bot_min_x = f64::INFINITY;
                        for &idx in &bs[i].idxs {
                            for p in &sub[idx] {
                                let np = npt(*p);
                                if np[1] <= b.1 + 0.16 {
                                    top_min_x = top_min_x.min(np[0]);
                                    top_max_x = top_max_x.max(np[0]);
                                }
                                if np[0] >= b.2 - 0.24 {
                                    rw_min_y = rw_min_y.min(np[1]);
                                    rw_max_y = rw_max_y.max(np[1]);
                                }
                                if np[1] >= b.3 - 0.12 {
                                    bot_min_x = bot_min_x.min(np[0]);
                                }
                            }
                        }
                        top_min_x.is_finite()
                            && top_max_x - top_min_x >= 0.26
                            && rw_min_y.is_finite()
                            && rw_max_y - rw_min_y >= 0.56
                            && bot_min_x.is_finite()
                            && bot_min_x >= b.0 + 0.32 * (b.2 - b.0)
                    })
                    .collect();
                if hzs.len() == 1 {
                    let hz = hzs[0];
                    let hzb = nbox(hz);
                    let bars: Vec<usize> = rem.into_iter().filter(|&i| i != hz).collect();
                    if let Some((ih1, ih2, bot)) = check_three_bars(bars, lvb.0.min(hzb.0), hzb.2) {
                        seq = Some(vec![lv, hz, ih1, ih2, bot]);
                    }
                }
            }
        } else if cores.len() == 6 {
            let mut lvs = Vec::new();
            let mut rvs = Vec::new();
            for &i in &cores {
                let (t, botp) = endpoints(i);
                let b = nbox(i);
                if b.1 <= 0.24
                    && b.3 >= 0.76
                    && (b.2 - b.0) <= 0.28
                    && botp[1] >= t[1] + 0.58
                    && (t[0] - botp[0]).abs() <= 0.20
                {
                    if b.0 <= 0.34 {
                        lvs.push(i);
                    }
                    if b.2 >= 0.66 && b.0 >= 0.54 {
                        rvs.push(i);
                    }
                }
            }
            if lvs.len() == 1 && rvs.len() == 1 && lvs[0] != rvs[0] {
                let (lv, rv) = (lvs[0], rvs[0]);
                let (lvb, rvb) = (nbox(lv), nbox(rv));
                if rvb.0 >= lvb.2 + 0.16 {
                    let rem: Vec<usize> = cores
                        .iter()
                        .copied()
                        .filter(|&i| i != lv && i != rv)
                        .collect();
                    let tbs: Vec<usize> = rem
                        .iter()
                        .copied()
                        .filter(|&i| {
                            let b = nbox(i);
                            let p0 = npt(bs[i].p0);
                            let p1 = npt(bs[i].p1);
                            let dx = (p1[0] - p0[0]).abs();
                            let dy = (p1[1] - p0[1]).abs();
                            b.1 <= 0.12
                                && b.3 <= 0.20
                                && (b.3 - b.1) <= 0.14
                                && dx >= 0.28
                                && dy <= 0.28 * dx
                                && (lvb.0 - 0.14..=lvb.2 + 0.20).contains(&b.0)
                                && (rvb.0 - 0.20..=rvb.2 + 0.14).contains(&b.2)
                        })
                        .collect();
                    if tbs.len() == 1 {
                        let tb = tbs[0];
                        let bars: Vec<usize> = rem.into_iter().filter(|&i| i != tb).collect();
                        if let Some((ih1, ih2, bot)) = check_three_bars(bars, lvb.0, rvb.2) {
                            seq = Some(vec![lv, tb, rv, ih1, ih2, bot]);
                        }
                    }
                }
            }
        } else if cores.len() == 4 {
            let archs: Vec<usize> = cores
                .iter()
                .copied()
                .filter(|&i| {
                    let b = nbox(i);
                    let bw = b.2 - b.0;
                    if b.0 > 0.30 || b.2 < 0.70 || b.1 > 0.14 || b.3 < 0.72 || bw < 0.48 {
                        return false;
                    }
                    let p0 = npt(bs[i].p0);
                    let p1 = npt(bs[i].p1);
                    if p0[1] < 0.64 || p1[1] < 0.64 || (p0[0] - p1[0]).abs() < 0.34 {
                        return false;
                    }
                    let mut l_min_y = f64::INFINITY;
                    let mut l_max_y = f64::NEG_INFINITY;
                    let mut r_min_y = f64::INFINITY;
                    let mut r_max_y = f64::NEG_INFINITY;
                    let mut t_min_x = f64::INFINITY;
                    let mut t_max_x = f64::NEG_INFINITY;
                    let mut has_mid_bot = false;
                    for &idx in &bs[i].idxs {
                        for p in &sub[idx] {
                            let np = npt(*p);
                            if np[0] <= b.0 + 0.24 * bw {
                                l_min_y = l_min_y.min(np[1]);
                                l_max_y = l_max_y.max(np[1]);
                            }
                            if np[0] >= b.2 - 0.24 * bw {
                                r_min_y = r_min_y.min(np[1]);
                                r_max_y = r_max_y.max(np[1]);
                            }
                            if np[1] <= b.1 + 0.16 {
                                t_min_x = t_min_x.min(np[0]);
                                t_max_x = t_max_x.max(np[0]);
                            }
                            if np[1] >= b.3 - 0.08
                                && np[0] >= b.0 + 0.30 * bw
                                && np[0] <= b.2 - 0.30 * bw
                            {
                                has_mid_bot = true;
                            }
                        }
                    }
                    !has_mid_bot
                        && l_min_y.is_finite()
                        && l_max_y - l_min_y >= 0.56
                        && r_min_y.is_finite()
                        && r_max_y - r_min_y >= 0.52
                        && t_min_x.is_finite()
                        && t_max_x - t_min_x >= 0.34
                })
                .collect();
            if archs.len() == 1 {
                let ar = archs[0];
                let arb = nbox(ar);
                let bars: Vec<usize> = cores.iter().copied().filter(|&i| i != ar).collect();
                if let Some((ih1, ih2, bot)) = check_three_bars(bars, arb.0, arb.2) {
                    seq = Some(vec![ar, ih1, ih2, bot]);
                }
            }
            if seq.is_none() {
                let lvs: Vec<usize> = cores
                    .iter()
                    .copied()
                    .filter(|&i| {
                        let (t, botp) = endpoints(i);
                        let b = nbox(i);
                        b.1 <= 0.26
                            && b.3 >= 0.78
                            && b.0 <= 0.26
                            && (b.2 - b.0) <= 0.28
                            && botp[1] >= t[1] + 0.58
                            && (t[0] - botp[0]).abs() <= 0.20
                    })
                    .collect();
                if lvs.len() == 1 {
                    let lv = lvs[0];
                    let lvb = nbox(lv);
                    let rem: Vec<usize> = cores.iter().copied().filter(|&i| i != lv).collect();
                    let hzbs: Vec<usize> = rem
                        .iter()
                        .copied()
                        .filter(|&i| {
                            if bs[i].idxs.len() != 1 {
                                return false;
                            }
                            let b = nbox(i);
                            let bw = b.2 - b.0;
                            if b.0 > lvb.2 + 0.16
                                || b.1 > 0.20
                                || b.2 < 0.82
                                || b.3 < 0.80
                                || bw < 0.52
                            {
                                return false;
                            }
                            let p0 = npt(bs[i].p0);
                            let p1 = npt(bs[i].p1);
                            if p0[0] > b.0 + 0.28 * bw
                                || p0[1] > b.1 + 0.22
                                || p1[0] > b.0 + 0.36 * bw
                                || p1[1] < b.3 - 0.18
                            {
                                return false;
                            }
                            let mut t_min_x = f64::INFINITY;
                            let mut t_max_x = f64::NEG_INFINITY;
                            let mut r_min_y = f64::INFINITY;
                            let mut r_max_y = f64::NEG_INFINITY;
                            let mut b_min_x = f64::INFINITY;
                            let mut b_max_x = f64::NEG_INFINITY;
                            for &idx in &bs[i].idxs {
                                for p in &sub[idx] {
                                    let np = npt(*p);
                                    if np[1] <= b.1 + 0.18 {
                                        t_min_x = t_min_x.min(np[0]);
                                        t_max_x = t_max_x.max(np[0]);
                                    }
                                    if np[0] >= b.2 - 0.22 * bw {
                                        r_min_y = r_min_y.min(np[1]);
                                        r_max_y = r_max_y.max(np[1]);
                                    }
                                    if np[1] >= b.3 - 0.14 {
                                        b_min_x = b_min_x.min(np[0]);
                                        b_max_x = b_max_x.max(np[0]);
                                    }
                                }
                            }
                            t_min_x.is_finite()
                                && t_max_x - t_min_x >= 0.36
                                && r_min_y.is_finite()
                                && r_max_y - r_min_y >= 0.58
                                && b_min_x.is_finite()
                                && b_max_x - b_min_x >= 0.36
                        })
                        .collect();
                    if hzbs.len() == 1 {
                        let hzb_id = hzbs[0];
                        let hzb = nbox(hzb_id);
                        let rungs: Vec<usize> = rem.into_iter().filter(|&i| i != hzb_id).collect();
                        if let Some((ih1, ih2, _)) =
                            check_two_rungs(&rungs, lvb.0.min(hzb.0), hzb.2)
                        {
                            seq = Some(vec![lv, hzb_id, ih1, ih2]);
                        }
                    }
                }
            }
        }
        let Some(seq) = seq else {
            return false;
        };
        if match_only {
            return true;
        }
        let mut sorted = seq.clone();
        sorted.sort_unstable();
        if seq != sorted {
            return false;
        }
        if let Some(&st) = stubs.first() {
            return verify_stub_slot(&bs, &seq, st);
        }
        true
    };

    let targets: Vec<char> =
        "目眼睡睛盼盯眨瞄瞧瞬瞳瞻睹睦瞎瞒眠眶眩眯睫睁瞅盲眉盾相省看着首想箱眷且助姐组祖租\
         日白百旧早明时晶田由申甲电男界留画畏胃果里重月朋服肚用同周肉丹册贝见页败观顶耳取聪非匪门间口回因国四西酉曲甘其世臣巨舟车"
            .chars()
            .collect();
    assert_eq!(targets.len(), 100);
    let text = targets
        .iter()
        .map(|c| c.to_string())
        .collect::<Vec<_>>()
        .join("\n---\n");

    let p64 = run_pages(text.clone(), 64.0, 7, false);
    let p80 = run_pages(text.clone(), 80.0, 7, false);
    let p64m = run_pages(text.clone(), 64.0, 7, true);
    let p80m = run_pages(text, 80.0, 7, true);

    let check_pos = |label: &str,
                     pages: &[Vec<Vec<[f64; 2]>>],
                     ch: char,
                     range: std::ops::Range<usize>,
                     allow_stub: bool| {
        let idx = targets.iter().position(|&x| x == ch).unwrap();
        let st = &pages[idx];
        assert!(
            check_mu_subcell(&st[range.clone()], false, allow_stub),
            "{ch} ({label}) range {range:?} (allow_stub={allow_stub}) failed canonical Rule 0a-24 order (len={})",
            st.len()
        );
    };

    for (c, range, stub) in [
        ('眼', 0..5, true),
        ('瞻', 0..5, true),
        ('瞒', 0..4, false),
        ('眶', 0..5, true),
        ('眉', 4..8, false),
        ('助', 0..5, false),
    ] {
        check_pos("64px", &p64, c, range, stub);
    }
    for (c, range, stub) in [
        ('睛', 0..5, true),
        ('盼', 0..4, false),
        ('睦', 0..6, false),
        ('眠', 0..5, false),
        ('眶', 0..5, false),
        ('眯', 0..4, false),
        ('睁', 0..4, false),
        ('瞅', 0..4, false),
    ] {
        check_pos("80px", &p80, c, range, stub);
    }
    for (c, range, stub) in [
        ('目', 0..5, true),
        ('眼', 0..5, true),
        ('睛', 0..4, false),
        ('盯', 0..5, true),
        ('瞄', 0..5, true),
        ('瞒', 0..5, true),
    ] {
        check_pos("64px, m14", &p64m, c, range, stub);
    }
    for (c, range, stub) in [
        ('眼', 0..4, false),
        ('瞬', 0..5, true),
        ('瞻', 0..5, true),
        ('眠', 0..5, true),
        ('眶', 0..5, true),
        ('瞅', 0..5, false),
        ('相', 4..9, true),
    ] {
        check_pos("80px, m14", &p80m, c, range, stub);
    }

    let negs: Vec<char> =
        "日白百旧早明时晶田由申甲电男界留画畏胃果里重月朋服肚用同周肉丹册贝见页败观顶耳取聪非匪门间口回因国四西酉曲甘其世臣巨舟车"
            .chars()
            .collect();
    assert_eq!(negs.len(), 60);
    for (label, pages) in [
        ("64px", &p64),
        ("80px", &p80),
        ("64px, m14", &p64m),
        ("80px, m14", &p80m),
    ] {
        for neg in &negs {
            let st = &pages[targets.iter().position(|x| x == neg).unwrap()];
            for win_len in 4..=8 {
                for w in st.windows(win_len) {
                    assert!(
                        !check_mu_subcell(w, true, true),
                        "{neg} ({label}) negative window(len={win_len}) matched Rule 0a-24"
                    );
                }
            }
        }
    }
}

#[test]
fn rule_0a25_ri_bai_compounds_real_font_order() {
    use handwriting_core::writerstudio::{Compensation, Mode, Options, generate};
    use handwriting_core::{
        Cancellation, FontBook, LayoutStyle, Limits, Parameters, RenderRequest,
    };
    use serde_json::Value;
    use std::path::Path;

    let font_path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/font_assets/霞鹜文楷.ttf");
    let font_bytes = std::fs::read(&font_path).expect("bundled LXGW WenKai font");
    let fonts = FontBook::new(&font_bytes, &[]).expect("load FontBook");

    let targets: Vec<char> =
        "日早明时旧晴晒晚暖暗晓映旺星是量易最景显晶间旬旨旦白百的皇皆皂皓拍柏怕迫珀泉碧晋口回因国四西目眼睡睛且助自具月朋服肚用同周肉丹册贝见页败观顶耳取聪非匪门问闭田由申甲电男界留画果里重车舟石立矢牛生皿血甘"
            .chars()
            .collect();
    assert_eq!(targets.len(), 100);
    let text = targets
        .iter()
        .map(|c| c.to_string())
        .collect::<Vec<_>>()
        .join("\n---\n")
        + "\n";

    let run_pages =
        |text: String, font_size: f32, seed: u64, margin_14mm: bool| -> Vec<Vec<Vec<[f64; 2]>>> {
            let params = if margin_14mm {
                let scale = 1036.0f32 / 1000.0;
                Parameters {
                    width: Some(1036),
                    height: Some(420),
                    font_size: font_size * scale,
                    line_spacing: (font_size * 1.9).round() * scale,
                    left_margin: 98.0,
                    right_margin: 98.0,
                    top_margin: 98.0,
                    bottom_margin: 98.0,
                    layout_style: LayoutStyle::Homework,
                    strikethrough_probability: 0.0,
                    seed,
                    preview: false,
                    ..Parameters::default()
                }
            } else {
                Parameters {
                    width: Some(1000),
                    height: Some(405),
                    font_size,
                    line_spacing: (font_size * 1.9).round(),
                    layout_style: LayoutStyle::Homework,
                    strikethrough_probability: 0.0,
                    seed,
                    preview: false,
                    ..Parameters::default()
                }
            };
            let options = Options {
                width_mm: 148.0,
                pen_mm: 0.35,
                compensation: Compensation::Off,
                mode: Mode::Hybrid,
                dot_dab: false,
                page: None,
            };
            let req = RenderRequest {
                text,
                params,
                fonts: fonts.clone(),
                limits: Limits::default(),
                background: None,
                extra_backgrounds: Vec::new(),
            };
            let book = generate(&req, options, &Cancellation::default(), |_| Ok(())).unwrap();
            let mut buf = Vec::new();
            book.write_plotter_json(&mut buf, &Cancellation::default())
                .unwrap();
            let json: Value = serde_json::from_slice(&buf).unwrap();
            json["pages"]
                .as_array()
                .unwrap()
                .iter()
                .map(|pg| {
                    let mut out = Vec::new();
                    for blk in pg["blocks"].as_array().unwrap() {
                        for st in blk["strokes"].as_array().unwrap() {
                            if st["kind"].as_str() == Some("extra") {
                                continue;
                            }
                            let pts: Vec<[f64; 2]> = st["pts"]
                                .as_array()
                                .unwrap()
                                .iter()
                                .map(|p| [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()])
                                .collect();
                            if pts.len() >= 2 {
                                out.push(pts);
                            }
                        }
                    }
                    out
                })
                .collect()
        };

    struct BBox {
        idxs: Vec<usize>,
        left: f64,
        top: f64,
        right: f64,
        bottom: f64,
        p0: [f64; 2],
        p1: [f64; 2],
    }

    let uf_batches = |sub: &[Vec<[f64; 2]>]| -> Vec<BBox> {
        let n = sub.len();
        let mut parent: Vec<usize> = (0..n).collect();
        let find = |parent: &mut [usize], mut x: usize| {
            while parent[x] != x {
                parent[x] = parent[parent[x]];
                x = parent[x];
            }
            x
        };
        for i in 0..n {
            for j in (i + 1)..n {
                let mut touch = false;
                for pa in [sub[i][0], *sub[i].last().unwrap()] {
                    for pb in [sub[j][0], *sub[j].last().unwrap()] {
                        if (pa[0] - pb[0]).powi(2) + (pa[1] - pb[1]).powi(2) <= 0.205_f64.powi(2) {
                            touch = true;
                        }
                    }
                }
                if touch {
                    let ra = find(&mut parent, i);
                    let rb = find(&mut parent, j);
                    if ra != rb {
                        parent[ra.max(rb)] = ra.min(rb);
                    }
                }
            }
        }
        let mut groups: Vec<Vec<usize>> = vec![Vec::new(); n];
        for i in 0..n {
            let r = find(&mut parent, i);
            groups[r].push(i);
        }
        let mut bs: Vec<BBox> = groups
            .into_iter()
            .filter(|g| !g.is_empty())
            .map(|idxs| {
                let mut l = f64::INFINITY;
                let mut t = f64::INFINITY;
                let mut r = f64::NEG_INFINITY;
                let mut b = f64::NEG_INFINITY;
                for &k in &idxs {
                    for p in &sub[k] {
                        l = l.min(p[0]);
                        t = t.min(p[1]);
                        r = r.max(p[0]);
                        b = b.max(p[1]);
                    }
                }
                BBox {
                    p0: sub[idxs[0]][0],
                    p1: *sub[*idxs.last().unwrap()].last().unwrap(),
                    idxs,
                    left: l,
                    top: t,
                    right: r,
                    bottom: b,
                }
            })
            .collect();
        bs.sort_by_key(|b| b.idxs[0]);
        bs
    };

    let insert_stub = |bs: &[BBox], seq: &mut Vec<usize>, st: usize| {
        let sb = &bs[st];
        let sx = 0.5 * (sb.left + sb.right);
        let sy = 0.5 * (sb.top + sb.bottom);
        let best_pos = seq
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| {
                let d2 = |ci: usize| {
                    let cb = &bs[ci];
                    let px = sx.clamp(cb.left, cb.right);
                    let py = sy.clamp(cb.top, cb.bottom);
                    (sx - px).powi(2) + (sy - py).powi(2)
                };
                d2(**a).total_cmp(&d2(**b))
            })
            .map(|(pos, _)| pos)
            .unwrap();
        seq.insert(best_pos + 1, st);
    };

    let verify_stub_slots = |bs: &[BBox], cores: &[usize], stubs: &[usize]| -> bool {
        let target: Vec<usize> = (0..bs.len()).collect();
        if stubs.is_empty() {
            return cores == target.as_slice();
        }
        if stubs.len() == 1 {
            let mut exp = cores.to_vec();
            insert_stub(bs, &mut exp, stubs[0]);
            return exp == target;
        }
        if stubs.len() == 2 {
            for perm in [[stubs[0], stubs[1]], [stubs[1], stubs[0]]] {
                let mut exp = cores.to_vec();
                insert_stub(bs, &mut exp, perm[0]);
                insert_stub(bs, &mut exp, perm[1]);
                if exp == target {
                    return true;
                }
            }
        }
        false
    };

    let check_ri_bai_subcell = |sub: &[Vec<[f64; 2]>],
                                match_only: bool,
                                allow_stub: bool|
     -> bool {
        let bs = uf_batches(sub);
        if !(3..=7).contains(&bs.len()) {
            return false;
        }
        let cl = bs.iter().map(|b| b.left).fold(f64::INFINITY, f64::min);
        let ct = bs.iter().map(|b| b.top).fold(f64::INFINITY, f64::min);
        let cr = bs.iter().map(|b| b.right).fold(f64::NEG_INFINITY, f64::max);
        let cb = bs
            .iter()
            .map(|b| b.bottom)
            .fold(f64::NEG_INFINITY, f64::max);
        let cw = cr - cl;
        let ch = cb - ct;
        if !(cw.is_finite() && ch.is_finite() && cw >= 1.15 && ch >= 1.40 && ch >= 0.52 * cw) {
            return false;
        }
        let mut stubs = Vec::new();
        let mut cores = Vec::new();
        for (i, b) in bs.iter().enumerate() {
            if (b.right - b.left) <= 0.17 * cw && (b.bottom - b.top) <= 0.09 * ch {
                stubs.push(i);
            } else {
                cores.push(i);
            }
        }
        if (!allow_stub && !stubs.is_empty()) || stubs.len() > 2 || !(3..=6).contains(&cores.len())
        {
            return false;
        }
        let stub_ok = stubs.iter().all(|&st| {
            let sb = &bs[st];
            cores.iter().any(|&ci| {
                let cb = &bs[ci];
                sb.left <= cb.right + 0.10 * cw
                    && sb.right >= cb.left - 0.10 * cw
                    && sb.top <= cb.bottom + 0.09 * ch
                    && sb.bottom >= cb.top - 0.09 * ch
            })
        });
        if !stub_ok {
            return false;
        }

        let match_ri_box = |box_ids: &[usize],
                            allow_fused_pie_lv: bool,
                            has_top_pie: bool|
         -> Option<Vec<usize>> {
            if !(3..=5).contains(&box_ids.len()) {
                return None;
            }
            let mut bl = f64::INFINITY;
            let mut bt = f64::INFINITY;
            let mut br = f64::NEG_INFINITY;
            let mut bb = f64::NEG_INFINITY;
            for &i in box_ids {
                let b = &bs[i];
                bl = bl.min(b.left);
                bt = bt.min(b.top);
                br = br.max(b.right);
                bb = bb.max(b.bottom);
            }
            let bw = br - bl;
            let bh = bb - bt;
            if !(bw.is_finite() && bh.is_finite() && bw >= 1.15 && bh >= 1.35 && bh >= 0.50 * bw) {
                return None;
            }
            let b_nbox = |i: usize| -> (f64, f64, f64, f64) {
                let b = &bs[i];
                (
                    (b.left - bl) / bw,
                    (b.top - bt) / bh,
                    (b.right - bl) / bw,
                    (b.bottom - bt) / bh,
                )
            };
            let b_npt = |p: [f64; 2]| -> [f64; 2] { [(p[0] - bl) / bw, (p[1] - bt) / bh] };
            let b_endpts = |i: usize| -> ([f64; 2], [f64; 2]) {
                let p0 = b_npt(bs[i].p0);
                let p1 = b_npt(bs[i].p1);
                if p0[1] <= p1[1] { (p0, p1) } else { (p1, p0) }
            };
            let check_one_rung =
                |ih: usize, x_lo: f64, x_hi: f64, y_lo: f64, y_hi: f64| -> Option<f64> {
                    let b = b_nbox(ih);
                    let p0 = b_npt(bs[ih].p0);
                    let p1 = b_npt(bs[ih].p1);
                    let dx = (p1[0] - p0[0]).abs();
                    let dy = (p1[1] - p0[1]).abs();
                    let cy = 0.5 * (b.1 + b.3);
                    let w_box = (x_hi - x_lo).max(0.25);
                    ((b.3 - b.1) <= 0.15
                        && dx >= 0.24
                        && dy <= 0.30 * dx
                        && (y_lo..=y_hi).contains(&cy)
                        && b.0 >= x_lo - 0.10
                        && b.2 <= x_hi + 0.12
                        && (b.2 - b.0) >= 0.30 * w_box)
                        .then_some(cy)
                };
            let check_rung_and_bot = |mut bars: Vec<usize>,
                                      x_lo: f64,
                                      x_hi: f64,
                                      y_lo: f64,
                                      y_hi: f64|
             -> Option<(usize, usize)> {
                if bars.len() != 2 {
                    return None;
                }
                bars.sort_by(|&a, &b| {
                    let ba = b_nbox(a);
                    let bb = b_nbox(b);
                    (0.5 * (ba.1 + ba.3)).total_cmp(&(0.5 * (bb.1 + bb.3)))
                });
                let cy1 = check_one_rung(bars[0], x_lo, x_hi, y_lo, y_hi)?;
                let bot = bars[1];
                let botb = b_nbox(bot);
                let p0 = b_npt(bs[bot].p0);
                let p1 = b_npt(bs[bot].p1);
                let dx = (p1[0] - p0[0]).abs();
                let dy = (p1[1] - p0[1]).abs();
                let cy2 = 0.5 * (botb.1 + botb.3);
                let w_box = (x_hi - x_lo).max(0.25);
                ((0.76..=1.00).contains(&cy2)
                    && botb.3 >= 0.78
                    && cy2 >= cy1 + 0.18
                    && (botb.3 - botb.1) <= 0.16
                    && dx >= 0.24
                    && dy <= 0.30 * dx
                    && botb.0 >= x_lo - 0.12
                    && botb.2 <= x_hi + 0.20
                    && (botb.2 - botb.0) >= 0.35 * w_box)
                    .then_some((bars[0], bot))
            };
            let classify_lv = |i: usize| -> Option<bool> {
                let (t, botp) = b_endpts(i);
                let b = b_nbox(i);
                if b.1 <= 0.22
                    && b.3 >= 0.76
                    && b.0 <= 0.32
                    && (b.2 - b.0) <= 0.30
                    && botp[1] >= t[1] + 0.58
                    && (t[0] - botp[0]).abs() <= 0.20
                {
                    return Some(false);
                }
                if allow_fused_pie_lv
                    && bh >= 0.95 * bw
                    && b.0 <= 0.25
                    && b.2 <= 0.66
                    && (b.2 - b.0) >= 0.22
                    && b.1 <= 0.08
                    && b.3 >= 0.84
                    && t[1] <= 0.10
                    && (0.28..=0.68).contains(&t[0])
                    && botp[1] >= 0.82
                    && botp[0] <= 0.36
                    && t[0] >= botp[0] + 0.15
                {
                    let mut mid_min_x = f64::INFINITY;
                    let mut mid_max_x = f64::NEG_INFINITY;
                    for &idx in &bs[i].idxs {
                        for &p in &sub[idx] {
                            let np = b_npt(p);
                            if (0.36..=0.76).contains(&np[1]) {
                                mid_min_x = mid_min_x.min(np[0]);
                                mid_max_x = mid_max_x.max(np[0]);
                            }
                        }
                    }
                    if mid_min_x.is_finite()
                        && mid_max_x.is_finite()
                        && mid_min_x <= 0.26
                        && mid_max_x <= 0.38
                    {
                        return Some(true);
                    }
                }
                None
            };

            if box_ids.len() == 4 {
                let lvs: Vec<(usize, bool)> = box_ids
                    .iter()
                    .copied()
                    .filter_map(|i| classify_lv(i).map(|is_pie| (i, is_pie)))
                    .collect();
                if lvs.len() != 1 {
                    return None;
                }
                let (lv, is_pie_lv) = lvs[0];
                let lvb = b_nbox(lv);
                let rem: Vec<usize> = box_ids.iter().copied().filter(|&i| i != lv).collect();
                let rung_y = if is_pie_lv {
                    (0.44, 0.74)
                } else {
                    (0.32, 0.68)
                };
                let rw_min_span = if is_pie_lv { 0.46 } else { 0.56 };
                let hz_max_x0 = if is_pie_lv { 0.46 } else { lvb.2 + 0.22 };
                let hzs: Vec<usize> = rem
                    .iter()
                    .copied()
                    .filter(|&i| {
                        let b = b_nbox(i);
                        let top_ok = if is_pie_lv {
                            (0.14..=0.42).contains(&b.1)
                        } else {
                            b.1 <= 0.18
                        };
                        if !(top_ok
                            && b.0 >= lvb.0 - 0.18
                            && b.0 <= hz_max_x0
                            && b.2 >= 0.68
                            && b.3 >= 0.68
                            && (b.2 - b.0) >= 0.36)
                        {
                            return false;
                        }
                        let mut top_min_x = f64::INFINITY;
                        let mut top_max_x = f64::NEG_INFINITY;
                        let mut rw_min_y = f64::INFINITY;
                        let mut rw_max_y = f64::NEG_INFINITY;
                        let mut bot_min_x = f64::INFINITY;
                        for &idx in &bs[i].idxs {
                            for &p in &sub[idx] {
                                let np = b_npt(p);
                                if np[1] <= b.1 + 0.16 {
                                    top_min_x = top_min_x.min(np[0]);
                                    top_max_x = top_max_x.max(np[0]);
                                }
                                if np[0] >= b.2 - 0.24 {
                                    rw_min_y = rw_min_y.min(np[1]);
                                    rw_max_y = rw_max_y.max(np[1]);
                                }
                                if np[1] >= b.3 - 0.12 {
                                    bot_min_x = bot_min_x.min(np[0]);
                                }
                            }
                        }
                        top_min_x.is_finite()
                            && top_max_x - top_min_x >= 0.26
                            && rw_min_y.is_finite()
                            && rw_max_y - rw_min_y >= rw_min_span
                            && bot_min_x.is_finite()
                            && bot_min_x >= b.0 + 0.32 * (b.2 - b.0)
                    })
                    .collect();
                if hzs.len() != 1 {
                    return None;
                }
                let hz = hzs[0];
                let hzb = b_nbox(hz);
                let bars: Vec<usize> = rem.into_iter().filter(|&i| i != hz).collect();
                let (ih, bot) =
                    check_rung_and_bot(bars, lvb.0.min(hzb.0), hzb.2, rung_y.0, rung_y.1)?;
                return Some(vec![lv, hz, ih, bot]);
            }

            if box_ids.len() == 5 {
                let mut lvs = Vec::new();
                let mut rvs = Vec::new();
                for &i in box_ids {
                    let (t, botp) = b_endpts(i);
                    let b = b_nbox(i);
                    if b.1 <= 0.24
                        && b.3 >= 0.74
                        && (b.2 - b.0) <= 0.28
                        && botp[1] >= t[1] + 0.54
                        && (t[0] - botp[0]).abs() <= 0.20
                    {
                        if b.0 <= 0.32 {
                            lvs.push(i);
                        }
                        if b.2 >= 0.66 && b.0 >= 0.54 {
                            rvs.push(i);
                        }
                    }
                }
                if lvs.len() != 1 || rvs.len() != 1 || lvs[0] == rvs[0] {
                    return None;
                }
                let (lv, rv) = (lvs[0], rvs[0]);
                let (lvb, rvb) = (b_nbox(lv), b_nbox(rv));
                if rvb.0.total_cmp(&(lvb.2 + 0.16)).is_lt() {
                    return None;
                }
                let rem: Vec<usize> = box_ids
                    .iter()
                    .copied()
                    .filter(|&i| i != lv && i != rv)
                    .collect();
                let tbs: Vec<usize> = rem
                    .iter()
                    .copied()
                    .filter(|&i| {
                        let b = b_nbox(i);
                        let p0 = b_npt(bs[i].p0);
                        let p1 = b_npt(bs[i].p1);
                        let dx = (p1[0] - p0[0]).abs();
                        let dy = (p1[1] - p0[1]).abs();
                        b.1 <= 0.12
                            && b.3 <= 0.22
                            && (b.3 - b.1) <= 0.14
                            && dx >= 0.28
                            && dy <= 0.28 * dx
                            && (lvb.0 - 0.14..=lvb.2 + 0.24).contains(&b.0)
                            && (rvb.0 - 0.22..=rvb.2 + 0.14).contains(&b.2)
                    })
                    .collect();
                if tbs.len() != 1 {
                    return None;
                }
                let tb = tbs[0];
                let bars: Vec<usize> = rem.into_iter().filter(|&i| i != tb).collect();
                let (ih, bot) = check_rung_and_bot(bars, lvb.0, rvb.2, 0.32, 0.68)?;
                return Some(vec![lv, tb, rv, ih, bot]);
            }

            if box_ids.len() == 3 {
                let arches: Vec<usize> = box_ids
                    .iter()
                    .copied()
                    .filter(|&i| {
                        let b = b_nbox(i);
                        let p0 = b_npt(bs[i].p0);
                        let p1 = b_npt(bs[i].p1);
                        if !(b.0 <= 0.22
                            && b.1 <= 0.14
                            && b.2 >= 0.78
                            && b.3 >= 0.72
                            && p0[1] >= 0.68
                            && p1[1] >= 0.68
                            && (p0[0] - p1[0]).abs() >= 0.42)
                        {
                            return false;
                        }
                        let mut lw_min = f64::INFINITY;
                        let mut lw_max = f64::NEG_INFINITY;
                        let mut top_min = f64::INFINITY;
                        let mut top_max = f64::NEG_INFINITY;
                        let mut rw_min = f64::INFINITY;
                        let mut rw_max = f64::NEG_INFINITY;
                        for &idx in &bs[i].idxs {
                            for &p in &sub[idx] {
                                let np = b_npt(p);
                                if np[0] <= b.0 + 0.24 {
                                    lw_min = lw_min.min(np[1]);
                                    lw_max = lw_max.max(np[1]);
                                }
                                if np[1] <= b.1 + 0.16 {
                                    top_min = top_min.min(np[0]);
                                    top_max = top_max.max(np[0]);
                                }
                                if np[0] >= b.2 - 0.24 {
                                    rw_min = rw_min.min(np[1]);
                                    rw_max = rw_max.max(np[1]);
                                }
                            }
                        }
                        lw_min.is_finite()
                            && lw_max - lw_min >= 0.56
                            && top_min.is_finite()
                            && top_max - top_min >= 0.42
                            && rw_min.is_finite()
                            && rw_max - rw_min >= 0.56
                    })
                    .collect();
                if arches.len() == 1 {
                    let arch = arches[0];
                    let ab = b_nbox(arch);
                    let bars: Vec<usize> = box_ids.iter().copied().filter(|&i| i != arch).collect();
                    if let Some((ih, bot)) = check_rung_and_bot(bars, ab.0, ab.2, 0.32, 0.68) {
                        return Some(vec![arch, ih, bot]);
                    }
                }

                let lvs: Vec<(usize, bool)> = box_ids
                    .iter()
                    .copied()
                    .filter_map(|i| classify_lv(i).map(|is_pie| (i, is_pie)))
                    .collect();
                if lvs.len() != 1 {
                    return None;
                }
                let (lv, is_pie_lv) = lvs[0];
                let lvb = b_nbox(lv);
                let rem: Vec<usize> = box_ids.iter().copied().filter(|&i| i != lv).collect();
                let rung_y = if is_pie_lv {
                    (0.44, 0.74)
                } else {
                    (0.32, 0.68)
                };
                let rw_min_span = if is_pie_lv { 0.48 } else { 0.58 };
                let hz_max_x0 = if is_pie_lv { 0.46 } else { lvb.2 + 0.24 };
                let hzbs: Vec<usize> = rem
                    .iter()
                    .copied()
                    .filter(|&i| {
                        if !has_top_pie
                            && !is_pie_lv
                            && bw >= 2.0
                            && bh >= 2.0
                            && bs[i].idxs.len() >= 2
                        {
                            let has_flat_seal = bs[i].idxs.iter().any(|&idx| {
                                let mut sl = f64::INFINITY;
                                let mut st = f64::INFINITY;
                                let mut sr = f64::NEG_INFINITY;
                                let mut sb = f64::NEG_INFINITY;
                                for &p in &sub[idx] {
                                    sl = sl.min(p[0]);
                                    st = st.min(p[1]);
                                    sr = sr.max(p[0]);
                                    sb = sb.max(p[1]);
                                }
                                (sr - sl) >= 0.55 * bw
                                    && (sb - st) <= 0.25 * bh
                                    && st >= bt + 0.72 * bh
                            });
                            if has_flat_seal {
                                return false;
                            }
                        }
                        let b = b_nbox(i);
                        let top_ok = if is_pie_lv {
                            (0.14..=0.42).contains(&b.1)
                        } else {
                            b.1 <= 0.18
                        };
                        let p1 = b_npt(bs[i].p1);
                        let box_w = b.2 - b.0;
                        if !(top_ok
                            && b.0 >= lvb.0 - 0.18
                            && b.0 <= hz_max_x0
                            && b.2 >= 0.72
                            && b.3 >= 0.80
                            && box_w >= 0.42
                            && p1[0] <= b.0 + 0.42 * box_w
                            && p1[1] >= 0.74)
                        {
                            return false;
                        }
                        let mut t_min_x = f64::INFINITY;
                        let mut t_max_x = f64::NEG_INFINITY;
                        let mut r_min_y = f64::INFINITY;
                        let mut r_max_y = f64::NEG_INFINITY;
                        let mut b_min_x = f64::INFINITY;
                        let mut b_max_x = f64::NEG_INFINITY;
                        for &idx in &bs[i].idxs {
                            for &p in &sub[idx] {
                                let np = b_npt(p);
                                if np[1] <= b.1 + 0.18 {
                                    t_min_x = t_min_x.min(np[0]);
                                    t_max_x = t_max_x.max(np[0]);
                                }
                                if np[0] >= b.2 - 0.22 * box_w {
                                    r_min_y = r_min_y.min(np[1]);
                                    r_max_y = r_max_y.max(np[1]);
                                }
                                if np[1] >= b.3 - 0.14 {
                                    b_min_x = b_min_x.min(np[0]);
                                    b_max_x = b_max_x.max(np[0]);
                                }
                            }
                        }
                        t_min_x.is_finite()
                            && t_max_x - t_min_x >= 0.34
                            && r_min_y.is_finite()
                            && r_max_y - r_min_y >= rw_min_span
                            && b_min_x.is_finite()
                            && b_max_x - b_min_x >= 0.34
                    })
                    .collect();
                if hzbs.len() != 1 {
                    return None;
                }
                let hzb_id = hzbs[0];
                let hzb = b_nbox(hzb_id);
                let ih_ids: Vec<usize> = rem.into_iter().filter(|&i| i != hzb_id).collect();
                if ih_ids.len() == 1
                    && check_one_rung(ih_ids[0], lvb.0.min(hzb.0), hzb.2, rung_y.0, rung_y.1)
                        .is_some()
                {
                    return Some(vec![lv, hzb_id, ih_ids[0]]);
                }
            }
            None
        };

        let mut matched = if (3..=5).contains(&cores.len()) {
            match_ri_box(&cores, true, false)
        } else {
            None
        };
        if matched.is_none() && (4..=6).contains(&cores.len()) && ch >= 0.85 * cw {
            let nbox = |i: usize| -> (f64, f64, f64, f64) {
                let b = &bs[i];
                (
                    (b.left - cl) / cw,
                    (b.top - ct) / ch,
                    (b.right - cl) / cw,
                    (b.bottom - ct) / ch,
                )
            };
            let npt = |p: [f64; 2]| -> [f64; 2] { [(p[0] - cl) / cw, (p[1] - ct) / ch] };
            let endpoints = |i: usize| -> ([f64; 2], [f64; 2]) {
                let p0 = npt(bs[i].p0);
                let p1 = npt(bs[i].p1);
                if p0[1] <= p1[1] { (p0, p1) } else { (p1, p0) }
            };
            let mut matches = Vec::new();
            for &tp in &cores {
                let tb = nbox(tp);
                let (t, botp) = endpoints(tp);
                if !(tb.1 <= 0.08
                    && (0.12..=0.40).contains(&(tb.3 - tb.1))
                    && (tb.2 - tb.0) <= 0.50
                    && tb.0 >= 0.04
                    && tb.2 <= 0.72
                    && botp[1] >= t[1] + 0.10
                    && t[0] >= botp[0] + 0.04)
                {
                    continue;
                }
                let rem_box: Vec<usize> = cores.iter().copied().filter(|&i| i != tp).collect();
                let box_top_norm = rem_box
                    .iter()
                    .map(|&i| nbox(i).1)
                    .fold(f64::INFINITY, f64::min);
                if !(box_top_norm.is_finite()
                    && (0.14..=0.42).contains(&box_top_norm)
                    && tb.3 <= box_top_norm + 0.14)
                {
                    continue;
                }
                if let Some(box_seq) = match_ri_box(&rem_box, false, true) {
                    let mut full = Vec::with_capacity(1 + box_seq.len());
                    full.push(tp);
                    full.extend(box_seq);
                    matches.push(full);
                }
            }
            if matches.len() == 1 {
                matched = matches.pop();
            }
        }
        let Some(ordered_cores) = matched else {
            return false;
        };
        if match_only {
            return true;
        }
        verify_stub_slots(&bs, &ordered_cores, &stubs)
    };

    let p64 = run_pages(text.clone(), 64.0, 7, false);
    let p80 = run_pages(text.clone(), 80.0, 7, false);
    let p64m = run_pages(text.clone(), 64.0, 7, true);
    let p80m = run_pages(text, 80.0, 7, true);

    let check_pos = |label: &str,
                     pages: &[Vec<Vec<[f64; 2]>>],
                     ch: char,
                     range: std::ops::Range<usize>,
                     allow_stub: bool| {
        let idx = targets.iter().position(|&x| x == ch).unwrap();
        let st = &pages[idx];
        assert!(
            check_ri_bai_subcell(&st[range.clone()], false, allow_stub),
            "{ch} ({label}) range {range:?} (allow_stub={allow_stub}) failed canonical Rule 0a-25 order (len={})",
            st.len()
        );
    };

    for (c, range, stub) in [
        ('日', 0..4, true),
        ('时', 0..3, false),
        ('晒', 0..4, false),
        ('暖', 0..3, false),
        ('晶', 9..13, true),
        ('的', 0..5, true),
        ('皆', 6..10, true),
    ] {
        check_pos("64px", &p64, c, range, stub);
    }
    for (c, range, stub) in [
        ('白', 0..5, true),
        ('百', 1..6, true),
        ('皓', 0..5, true),
        ('怕', 3..8, true),
        ('迫', 3..8, false),
    ] {
        check_pos("80px", &p80, c, range, stub);
    }
    for (c, range, stub) in [('暖', 0..4, true), ('白', 0..5, true), ('珀', 5..9, true)] {
        check_pos("64px, m14", &p64m, c, range, stub);
    }
    for (c, range, stub) in [
        ('旦', 0..4, true),
        ('白', 0..5, true),
        ('皆', 6..10, true),
        ('迫', 0..5, true),
        ('晋', 6..11, false),
    ] {
        check_pos("80px, m14", &p80m, c, range, stub);
    }

    let negs: Vec<char> =
        "口回因国四西目眼睡睛且助自具月朋服肚用同周肉丹册贝见页败观顶耳取聪非匪门问闭田由申甲电男界留画果里重车舟石立矢牛生皿血甘"
            .chars()
            .collect();
    assert_eq!(negs.len(), 60);
    let separable = |st: &[Vec<[f64; 2]>], start: usize, end: usize| -> bool {
        let mut cl = f64::INFINITY;
        let mut ct = f64::INFINITY;
        let mut cr = f64::NEG_INFINITY;
        let mut cb = f64::NEG_INFINITY;
        for s in &st[start..end] {
            for p in s {
                cl = cl.min(p[0]);
                ct = ct.min(p[1]);
                cr = cr.max(p[0]);
                cb = cb.max(p[1]);
            }
        }
        let cw = cr - cl;
        let ch = cb - ct;
        if !(cw.is_finite() && ch.is_finite() && cw > 0.0 && ch > 0.0) {
            return false;
        }
        let (x0, x1) = (cl - 0.04 * cw, cr + 0.04 * cw);
        let (y0, y1) = (ct - 0.04 * ch, cb + 0.04 * ch);
        for (i, s) in st.iter().enumerate() {
            if (start..end).contains(&i) {
                continue;
            }
            if s.iter()
                .any(|p| p[0] > x0 && p[0] < x1 && p[1] > y0 && p[1] < y1)
            {
                return false;
            }
        }
        true
    };
    for (label, pages) in [
        ("64px", &p64),
        ("80px", &p80),
        ("64px, m14", &p64m),
        ("80px, m14", &p80m),
    ] {
        for neg in &negs {
            let st = &pages[targets.iter().position(|x| x == neg).unwrap()];
            if st.len() >= 3 {
                assert!(
                    !check_ri_bai_subcell(st, true, true),
                    "{neg} ({label}) full glyph matched Rule 0a-25"
                );
            }
            for win_len in 3..=8 {
                if win_len > st.len() {
                    continue;
                }
                for start in 0..=(st.len() - win_len) {
                    let end = start + win_len;
                    if !separable(st, start, end) {
                        continue;
                    }
                    assert!(
                        !check_ri_bai_subcell(&st[start..end], true, true),
                        "{neg} ({label}) separable window {start}..{end} matched Rule 0a-25"
                    );
                }
            }
        }
    }
}

#[test]
fn rule_0a26_zhi_compounds_real_font_order() {
    use handwriting_core::writerstudio::{Compensation, Mode, Options, generate};
    use handwriting_core::{
        Cancellation, FontBook, LayoutStyle, Limits, Parameters, RenderRequest,
    };
    use serde_json::Value;
    use std::path::Path;

    let font_path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/font_assets/霞鹜文楷.ttf");
    let font_bytes = std::fs::read(&font_path).expect("bundled LXGW WenKai font");
    let fonts = FontBook::new(&font_bytes, &[]).expect("load FontBook");

    let targets: Vec<char> =
        "止正此些歪是定提堤匙政证征怔症整徒陡捷足跑距跟路跳踢踩踏跌跨跃践跛趾踪趴蹲柴紫肯上下卡占点卓叔工干土士王玉主丰十木本未末牛生出山日白百目且田由申甲口回月耳非马车石贝见页矢立舟门巾片开井平半米火水永心斤"
            .chars()
            .collect();
    assert_eq!(targets.len(), 100);
    let text = targets
        .iter()
        .map(|c| c.to_string())
        .collect::<Vec<_>>()
        .join("\n---\n")
        + "\n";

    let run_pages =
        |text: String, font_size: f32, seed: u64, margin_14mm: bool| -> Vec<Vec<Vec<[f64; 2]>>> {
            let params = if margin_14mm {
                let scale = 1036.0f32 / 1000.0;
                Parameters {
                    width: Some(1036),
                    height: Some(420),
                    font_size: font_size * scale,
                    line_spacing: (font_size * 1.9).round() * scale,
                    left_margin: 98.0,
                    right_margin: 98.0,
                    top_margin: 98.0,
                    bottom_margin: 98.0,
                    layout_style: LayoutStyle::Homework,
                    strikethrough_probability: 0.0,
                    seed,
                    preview: false,
                    ..Parameters::default()
                }
            } else {
                Parameters {
                    width: Some(1000),
                    height: Some(405),
                    font_size,
                    line_spacing: (font_size * 1.9).round(),
                    layout_style: LayoutStyle::Homework,
                    strikethrough_probability: 0.0,
                    seed,
                    preview: false,
                    ..Parameters::default()
                }
            };
            let options = Options {
                width_mm: 148.0,
                pen_mm: 0.35,
                compensation: Compensation::Off,
                mode: Mode::Hybrid,
                dot_dab: false,
                page: None,
            };
            let req = RenderRequest {
                text,
                params,
                fonts: fonts.clone(),
                limits: Limits::default(),
                background: None,
                extra_backgrounds: Vec::new(),
            };
            let book = generate(&req, options, &Cancellation::default(), |_| Ok(())).unwrap();
            let mut buf = Vec::new();
            book.write_plotter_json(&mut buf, &Cancellation::default())
                .unwrap();
            let json: Value = serde_json::from_slice(&buf).unwrap();
            json["pages"]
                .as_array()
                .unwrap()
                .iter()
                .map(|pg| {
                    let mut out = Vec::new();
                    for blk in pg["blocks"].as_array().unwrap() {
                        for st in blk["strokes"].as_array().unwrap() {
                            if st["kind"].as_str() == Some("extra") {
                                continue;
                            }
                            let pts: Vec<[f64; 2]> = st["pts"]
                                .as_array()
                                .unwrap()
                                .iter()
                                .map(|p| [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()])
                                .collect();
                            if pts.len() >= 2 {
                                out.push(pts);
                            }
                        }
                    }
                    out
                })
                .collect()
        };

    struct BBox {
        idxs: Vec<usize>,
        left: f64,
        top: f64,
        right: f64,
        bottom: f64,
        p0: [f64; 2],
        p1: [f64; 2],
    }

    let uf_batches = |sub: &[Vec<[f64; 2]>]| -> Vec<BBox> {
        let n = sub.len();
        let mut parent: Vec<usize> = (0..n).collect();
        let find = |parent: &mut [usize], mut x: usize| {
            while parent[x] != x {
                parent[x] = parent[parent[x]];
                x = parent[x];
            }
            x
        };
        for i in 0..n {
            for j in (i + 1)..n {
                let mut touch = false;
                for pa in [sub[i][0], *sub[i].last().unwrap()] {
                    for pb in [sub[j][0], *sub[j].last().unwrap()] {
                        if (pa[0] - pb[0]).powi(2) + (pa[1] - pb[1]).powi(2) <= 0.205_f64.powi(2) {
                            touch = true;
                        }
                    }
                }
                if touch {
                    let ra = find(&mut parent, i);
                    let rb = find(&mut parent, j);
                    if ra != rb {
                        parent[ra.max(rb)] = ra.min(rb);
                    }
                }
            }
        }
        let mut groups: Vec<Vec<usize>> = vec![Vec::new(); n];
        for i in 0..n {
            let r = find(&mut parent, i);
            groups[r].push(i);
        }
        let mut bs: Vec<BBox> = groups
            .into_iter()
            .filter(|g| !g.is_empty())
            .map(|idxs| {
                let mut l = f64::INFINITY;
                let mut t = f64::INFINITY;
                let mut r = f64::NEG_INFINITY;
                let mut b = f64::NEG_INFINITY;
                for &k in &idxs {
                    for p in &sub[k] {
                        l = l.min(p[0]);
                        t = t.min(p[1]);
                        r = r.max(p[0]);
                        b = b.max(p[1]);
                    }
                }
                BBox {
                    p0: sub[idxs[0]][0],
                    p1: *sub[*idxs.last().unwrap()].last().unwrap(),
                    idxs,
                    left: l,
                    top: t,
                    right: r,
                    bottom: b,
                }
            })
            .collect();
        bs.sort_by_key(|b| b.idxs[0]);
        bs
    };

    let insert_stub = |bs: &[BBox], seq: &mut Vec<usize>, st: usize| {
        let sb = &bs[st];
        let sx = 0.5 * (sb.left + sb.right);
        let sy = 0.5 * (sb.top + sb.bottom);
        let best_pos = seq
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| {
                let d2 = |ci: usize| {
                    let cb = &bs[ci];
                    let px = sx.clamp(cb.left, cb.right);
                    let py = sy.clamp(cb.top, cb.bottom);
                    (sx - px).powi(2) + (sy - py).powi(2)
                };
                d2(**a).total_cmp(&d2(**b))
            })
            .map(|(pos, _)| pos)
            .unwrap();
        seq.insert(best_pos + 1, st);
    };

    let verify_stub_slot = |bs: &[BBox], cores: &[usize], stubs: &[usize]| -> bool {
        let target: Vec<usize> = (0..bs.len()).collect();
        if stubs.is_empty() {
            return cores == target.as_slice();
        }
        if stubs.len() == 1 {
            let mut exp = cores.to_vec();
            insert_stub(bs, &mut exp, stubs[0]);
            return exp == target;
        }
        false
    };

    let check_zhi_subcell = |sub: &[Vec<[f64; 2]>], match_only: bool, allow_stub: bool| -> bool {
        let bs = uf_batches(sub);
        if !(4..=6).contains(&bs.len()) {
            return false;
        }
        let mut c_left = f64::INFINITY;
        let mut c_top = f64::INFINITY;
        let mut c_right = f64::NEG_INFINITY;
        let mut c_bottom = f64::NEG_INFINITY;
        for b in &bs {
            c_left = c_left.min(b.left);
            c_top = c_top.min(b.top);
            c_right = c_right.max(b.right);
            c_bottom = c_bottom.max(b.bottom);
        }
        let cw = c_right - c_left;
        let ch = c_bottom - c_top;
        if !(c_left.is_finite()
            && c_top.is_finite()
            && c_right.is_finite()
            && c_bottom.is_finite()
            && cw.is_finite()
            && ch.is_finite()
            && cw >= 1.30
            && ch >= 1.30
            && ch >= 0.30 * cw
            && ch <= 2.40 * cw)
        {
            return false;
        }
        let mut stub_ids = Vec::new();
        let mut core_ids = Vec::new();
        for (i, b) in bs.iter().enumerate() {
            if b.right - b.left <= 0.14 * cw && b.bottom - b.top <= 0.08 * ch {
                stub_ids.push(i);
            } else {
                core_ids.push(i);
            }
        }
        if !allow_stub && !stub_ids.is_empty() {
            return false;
        }
        let stub_ok = stub_ids.len() <= 1
            && (4..=5).contains(&core_ids.len())
            && stub_ids.iter().all(|&st| {
                let sb = &bs[st];
                core_ids.iter().any(|&ci| {
                    let cb = &bs[ci];
                    sb.left <= cb.right + 0.10 * cw
                        && sb.right >= cb.left - 0.10 * cw
                        && sb.top <= cb.bottom + 0.09 * ch
                        && sb.bottom >= cb.top - 0.09 * ch
                })
            });
        if !stub_ok {
            return false;
        }
        let nbox = |i: usize| -> (f64, f64, f64, f64) {
            let b = &bs[i];
            (
                (b.left - c_left) / cw,
                (b.top - c_top) / ch,
                (b.right - c_left) / cw,
                (b.bottom - c_top) / ch,
            )
        };
        let npt = |p: [f64; 2]| -> [f64; 2] { [(p[0] - c_left) / cw, (p[1] - c_top) / ch] };
        let is_finite_box = |b: (f64, f64, f64, f64)| {
            b.0.is_finite() && b.1.is_finite() && b.2.is_finite() && b.3.is_finite()
        };
        let is_finite_pt = |p: [f64; 2]| p[0].is_finite() && p[1].is_finite();

        let is_form_b = core_ids.len() == 5;
        let tb_cands: Vec<Option<usize>> = if is_form_b {
            core_ids.iter().copied().map(Some).collect()
        } else {
            vec![None]
        };
        let mut matches: Vec<Vec<usize>> = Vec::new();
        for tb_opt in tb_cands {
            let tbb_opt = if let Some(tb) = tb_opt {
                let tbb = nbox(tb);
                let tb_w = tbb.2 - tbb.0;
                let tb_h = tbb.3 - tbb.1;
                let tb_p0 = npt(bs[tb].p0);
                let tb_p1 = npt(bs[tb].p1);
                if !(is_finite_box(tbb)
                    && is_finite_pt(tb_p0)
                    && is_finite_pt(tb_p1)
                    && tbb.1 <= 0.10
                    && tbb.3 <= 0.22
                    && tb_w >= 0.42
                    && tb_h <= 0.16
                    && tb_p1[0] >= tb_p0[0] + 0.36
                    && (tb_p1[1] - tb_p0[1]).abs() <= 0.32 * (tb_p1[0] - tb_p0[0]))
                {
                    continue;
                }
                Some(tbb)
            } else {
                None
            };
            for &st in &core_ids {
                if Some(st) == tb_opt {
                    continue;
                }
                let sb = nbox(st);
                let sw = sb.2 - sb.0;
                let sh = sb.3 - sb.1;
                let scx = 0.5 * (sb.0 + sb.2);
                let st_p0 = npt(bs[st].p0);
                let st_p1 = npt(bs[st].p1);
                let st_anchor_ok = if let Some(tbb) = tbb_opt {
                    sb.1 >= tbb.1 - 0.03
                        && sb.1 <= tbb.3 + 0.12
                        && tbb.0 <= sb.0 - 0.04
                        && tbb.2 >= sb.2 + 0.16
                } else {
                    sb.1 <= 0.14
                };
                if !(is_finite_box(sb)
                    && is_finite_pt(st_p0)
                    && is_finite_pt(st_p1)
                    && sh >= 0.48
                    && sw <= 0.20
                    && sw <= 0.36 * sh
                    && (0.28..=0.72).contains(&scx)
                    && st_p1[1] >= st_p0[1] + 0.42
                    && (st_p1[0] - st_p0[0]).abs() <= 0.35 * (st_p1[1] - st_p0[1])
                    && st_anchor_ok)
                {
                    continue;
                }
                for &rb in &core_ids {
                    if rb == st || Some(rb) == tb_opt {
                        continue;
                    }
                    let rbb = nbox(rb);
                    let rb_w = rbb.2 - rbb.0;
                    let rb_h = rbb.3 - rbb.1;
                    let rb_cy = 0.5 * (rbb.1 + rbb.3);
                    let rb_p0 = npt(bs[rb].p0);
                    let rb_p1 = npt(bs[rb].p1);
                    let rb_below_tb = tbb_opt.is_none_or(|tbb| rbb.1 >= tbb.3 + 0.08);
                    if !(is_finite_box(rbb)
                        && is_finite_pt(rb_p0)
                        && is_finite_pt(rb_p1)
                        && (0.14..=0.56).contains(&rb_w)
                        && rb_h <= 0.16
                        && rb_h <= 0.48 * rb_w
                        && rbb.0 >= sb.0 - 0.05
                        && rbb.0 <= sb.2 + 0.14
                        && rbb.2 >= sb.2 + 0.12
                        && rb_cy >= sb.1 + 0.16 * sh
                        && rb_cy <= sb.3 - 0.14 * sh
                        && rb_p1[0] >= rb_p0[0] + 0.12
                        && (rb_p1[1] - rb_p0[1]).abs() <= 0.38 * (rb_p1[0] - rb_p0[0])
                        && rb_below_tb)
                    {
                        continue;
                    }
                    for &lv in &core_ids {
                        if lv == st || lv == rb || Some(lv) == tb_opt {
                            continue;
                        }
                        let lvb = nbox(lv);
                        let lw = lvb.2 - lvb.0;
                        let lh = lvb.3 - lvb.1;
                        let lv_p0 = npt(bs[lv].p0);
                        let lv_p1 = npt(bs[lv].p1);
                        if !(is_finite_box(lvb) && is_finite_pt(lv_p0) && is_finite_pt(lv_p1)) {
                            continue;
                        }
                        let mut bot_iter = core_ids
                            .iter()
                            .copied()
                            .filter(|&i| i != st && i != rb && i != lv && Some(i) != tb_opt);
                        let (Some(bot), None) = (bot_iter.next(), bot_iter.next()) else {
                            continue;
                        };
                        let botb = nbox(bot);
                        let bw = botb.2 - botb.0;
                        let bh = botb.3 - botb.1;
                        let bot_p0 = npt(bs[bot].p0);
                        let bot_p1 = npt(bs[bot].p1);
                        if !(is_finite_box(botb) && is_finite_pt(bot_p0) && is_finite_pt(bot_p1)) {
                            continue;
                        }
                        let is_bar_family = lvb.2 <= sb.0 + 0.05
                            && lvb.0 <= scx - 0.14
                            && lw <= 0.22
                            && lh >= 0.24
                            && lvb.1 >= sb.1 + 0.08 * sh
                            && lvb.1 <= sb.3 - 0.12 * sh
                            && lvb.3 >= sb.3 - 0.12
                            && lv_p1[1] >= lv_p0[1] + 0.20
                            && (lv_p1[0] - lv_p0[0]).abs() <= 0.55 * (lv_p1[1] - lv_p0[1])
                            && botb.0 <= lvb.0 + 0.06
                            && botb.2 >= sb.2 + 0.12
                            && bw >= 0.62
                            && botb.3 >= 0.88
                            && botb.1 >= sb.1 + 0.45 * sh
                            && rbb.3 <= botb.1 + 0.06
                            && sb.3 <= botb.3 + 0.04
                            && lvb.3 <= botb.3 + 0.05
                            && bot_p1[0] >= bot_p0[0] + 0.52
                            && ((bh <= 0.18
                                && (bot_p1[1] - bot_p0[1]).abs()
                                    <= 0.24 * (bot_p1[0] - bot_p0[0]))
                                || (bh <= 0.36 && bot_p1[1] <= bot_p0[1] - 0.05));
                        let is_na_family = lvb.0 <= 0.14
                            && lvb.2 <= sb.0 + 0.06
                            && (0.12..=0.46).contains(&lw)
                            && lh >= 0.28
                            && lvb.1 >= sb.1 + 0.08 * sh
                            && lvb.1 <= sb.3 - 0.08 * sh
                            && lvb.3 >= 0.82
                            && lv_p1[1] >= lv_p0[1] + 0.24
                            && lv_p0[0] >= lv_p1[0] + 0.10
                            && botb.0 >= lvb.0 + 0.04
                            && botb.0 <= lvb.2 + 0.12
                            && botb.0 <= sb.0 - 0.03
                            && botb.2 >= 0.88
                            && bw >= 0.55
                            && bh <= 0.52
                            && botb.3 >= 0.86
                            && rbb.3 <= botb.3 - 0.08
                            && sb.3 >= botb.1 - 0.06
                            && sb.3 <= botb.3 + 0.04
                            && bot_p1[0] >= bot_p0[0] + 0.48
                            && bot_p1[1] >= bot_p0[1] + 0.12;
                        if is_bar_family || is_na_family {
                            let mut cand = Vec::with_capacity(core_ids.len());
                            if let Some(tb) = tb_opt {
                                cand.push(tb);
                            }
                            cand.extend([st, rb, lv, bot]);
                            matches.push(cand);
                        }
                    }
                }
            }
        }
        if matches.len() != 1 {
            return false;
        }
        if match_only {
            return true;
        }
        let cores = matches.pop().unwrap();
        verify_stub_slot(&bs, &cores, &stub_ids)
    };

    let separable = |st: &[Vec<[f64; 2]>], start: usize, end: usize| -> bool {
        let mut cl = f64::INFINITY;
        let mut ct = f64::INFINITY;
        let mut cr = f64::NEG_INFINITY;
        let mut cb = f64::NEG_INFINITY;
        for s in &st[start..end] {
            for p in s {
                cl = cl.min(p[0]);
                ct = ct.min(p[1]);
                cr = cr.max(p[0]);
                cb = cb.max(p[1]);
            }
        }
        let cw = cr - cl;
        let ch = cb - ct;
        if !(cw.is_finite() && ch.is_finite() && cw > 0.0 && ch > 0.0) {
            return false;
        }
        let (x0, x1) = (cl - 0.04 * cw, cr + 0.04 * cw);
        let (y0, y1) = (ct - 0.04 * ch, cb + 0.04 * ch);
        for (i, s) in st.iter().enumerate() {
            if (start..end).contains(&i) {
                continue;
            }
            if s.iter()
                .any(|p| p[0] > x0 && p[0] < x1 && p[1] > y0 && p[1] < y1)
            {
                return false;
            }
        }
        true
    };

    let idx_of = |ch: char| -> usize { targets.iter().position(|&c| c == ch).unwrap() };

    let negs: Vec<char> =
        "上下卡占点卓叔工干土士王玉主丰十木本未末牛生出山日白百目且田由申甲口回月耳非马车石贝见页矢立舟门巾片开井平半米火水永心斤"
            .chars()
            .collect();
    assert_eq!(negs.len(), 60);

    type PosCase = (char, usize, usize, bool);
    let configs: &[(&str, f32, bool, &[PosCase])] = &[
        (
            "64_def",
            64.0,
            false,
            &[
                ('止', 0, 4, false),
                ('正', 0, 5, false),
                ('些', 0, 4, false),
                ('是', 3, 8, false),
                ('定', 3, 8, false),
                ('提', 6, 11, false),
                ('证', 3, 8, false),
                ('征', 3, 8, false),
                ('怔', 3, 8, false),
                ('症', 5, 10, false),
                ('跌', 3, 8, false),
                ('趾', 6, 10, false),
                ('肯', 0, 4, false),
            ],
        ),
        (
            "80_def",
            80.0,
            false,
            &[
                ('止', 0, 4, false),
                ('正', 0, 5, false),
                ('此', 0, 4, false),
                ('些', 0, 4, false),
                ('是', 4, 9, false),
                ('定', 3, 8, false),
                ('堤', 7, 12, false),
                ('证', 4, 9, false),
                ('症', 6, 11, false),
                ('跑', 4, 8, false),
                ('跟', 2, 7, false),
                ('跨', 2, 7, false),
                ('趴', 3, 7, false),
                ('肯', 0, 4, false),
            ],
        ),
        (
            "64_m14",
            64.0,
            true,
            &[
                ('止', 0, 4, false),
                ('正', 0, 5, false),
                ('此', 0, 4, false),
                ('些', 0, 4, false),
                ('是', 4, 9, false),
                ('定', 4, 9, false),
                ('提', 7, 12, false),
                ('堤', 8, 13, false),
                ('政', 0, 5, false),
                ('证', 3, 8, false),
                ('征', 3, 8, false),
                ('怔', 3, 8, false),
                ('症', 5, 10, false),
                ('距', 2, 7, false),
                ('跌', 4, 8, false),
                ('跛', 5, 9, false),
                ('柴', 0, 4, false),
                ('肯', 0, 4, false),
            ],
        ),
        (
            "80_m14",
            80.0,
            true,
            &[
                ('止', 0, 4, false),
                ('正', 0, 5, false),
                ('此', 0, 4, false),
                ('些', 0, 4, false),
                ('是', 4, 9, false),
                ('提', 7, 12, false),
                ('堤', 6, 10, false),
                ('证', 3, 8, false),
                ('征', 3, 8, false),
                ('症', 5, 10, false),
                ('跑', 2, 7, false),
                ('距', 4, 8, false),
                ('踢', 8, 12, false),
                ('践', 3, 7, false),
                ('跛', 2, 7, false),
                ('趾', 3, 7, false),
                ('趾', 7, 11, false),
                ('趴', 2, 7, false),
                ('紫', 0, 4, false),
            ],
        ),
    ];

    for &(label, font_size, margin_14mm, positives) in configs {
        let pages = run_pages(text.clone(), font_size, 7, margin_14mm);
        for &(ch, start, end, allow_stub) in positives {
            let st = &pages[idx_of(ch)];
            assert!(
                check_zhi_subcell(&st[start..end], false, allow_stub),
                "{ch} ({label}) slice {start}..{end} failed Rule 0a-26 order check"
            );
        }
        for &neg in &negs {
            let st = &pages[idx_of(neg)];
            if (4..=6).contains(&st.len()) {
                assert!(
                    !check_zhi_subcell(st, true, true),
                    "{neg} ({label}) full glyph matched Rule 0a-26"
                );
            }
            for win_len in 4..=6 {
                if win_len > st.len() {
                    continue;
                }
                for start in 0..=(st.len() - win_len) {
                    let end = start + win_len;
                    if !separable(st, start, end) {
                        continue;
                    }
                    assert!(
                        !check_zhi_subcell(&st[start..end], true, true),
                        "{neg} ({label}) separable window {start}..{end} matched Rule 0a-26"
                    );
                }
            }
        }
    }
}

#[test]
fn rule_0a27_tian_compounds_real_font_order() {
    use handwriting_core::writerstudio::{Compensation, Mode, Options, generate};
    use handwriting_core::{
        Cancellation, FontBook, LayoutStyle, Limits, Parameters, RenderRequest,
    };
    use serde_json::Value;
    use std::path::Path;

    let font_path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/font_assets/霞鹜文楷.ttf");
    let font_bytes = std::fs::read(&font_path).expect("bundled LXGW WenKai font");
    let fonts = FontBook::new(&font_bytes, &[]).expect("load FontBook");

    let targets: Vec<char> =
        "田由申甲男界留画畏胃思细累番略亩油邮抽迪轴届庙审伸神畅押鸭钾电雷苗笛福副幅富蓄果日白百旧早明时晶目眼睡睛且助自具口回因国四西月朋服肚用同周肉丹册贝见页耳取聪非匪门问闭止正此是定足车舟石立矢牛生皿血甘王"
            .chars()
            .collect();
    assert_eq!(targets.len(), 100);
    let text = targets
        .iter()
        .map(|c| c.to_string())
        .collect::<Vec<_>>()
        .join("\n---\n")
        + "\n";

    let run_pages =
        |text: String, font_size: f32, seed: u64, margin_14mm: bool| -> Vec<Vec<Vec<[f64; 2]>>> {
            let params = if margin_14mm {
                let scale = 1036.0f32 / 1000.0;
                Parameters {
                    width: Some(1036),
                    height: Some(420),
                    font_size: font_size * scale,
                    line_spacing: (font_size * 1.9).round() * scale,
                    left_margin: 98.0,
                    right_margin: 98.0,
                    top_margin: 98.0,
                    bottom_margin: 98.0,
                    layout_style: LayoutStyle::Homework,
                    strikethrough_probability: 0.0,
                    seed,
                    preview: false,
                    ..Parameters::default()
                }
            } else {
                Parameters {
                    width: Some(1000),
                    height: Some(405),
                    font_size,
                    line_spacing: (font_size * 1.9).round(),
                    layout_style: LayoutStyle::Homework,
                    strikethrough_probability: 0.0,
                    seed,
                    preview: false,
                    ..Parameters::default()
                }
            };
            let options = Options {
                width_mm: 148.0,
                pen_mm: 0.35,
                compensation: Compensation::Off,
                mode: Mode::Hybrid,
                dot_dab: false,
                page: None,
            };
            let req = RenderRequest {
                text,
                params,
                fonts: fonts.clone(),
                limits: Limits::default(),
                background: None,
                extra_backgrounds: Vec::new(),
            };
            let book = generate(&req, options, &Cancellation::default(), |_| Ok(())).unwrap();
            let mut buf = Vec::new();
            book.write_plotter_json(&mut buf, &Cancellation::default())
                .unwrap();
            let json: Value = serde_json::from_slice(&buf).unwrap();
            json["pages"]
                .as_array()
                .unwrap()
                .iter()
                .map(|pg| {
                    let mut out = Vec::new();
                    for blk in pg["blocks"].as_array().unwrap() {
                        for st in blk["strokes"].as_array().unwrap() {
                            if st["kind"].as_str() == Some("extra") {
                                continue;
                            }
                            let pts: Vec<[f64; 2]> = st["pts"]
                                .as_array()
                                .unwrap()
                                .iter()
                                .map(|p| [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()])
                                .collect();
                            if pts.len() >= 2 {
                                out.push(pts);
                            }
                        }
                    }
                    out
                })
                .collect()
        };

    struct BBox {
        idxs: Vec<usize>,
        left: f64,
        top: f64,
        right: f64,
        bottom: f64,
    }

    let uf_batches = |sub: &[Vec<[f64; 2]>]| -> Vec<BBox> {
        let n = sub.len();
        let mut parent: Vec<usize> = (0..n).collect();
        let find = |parent: &mut [usize], mut x: usize| {
            while parent[x] != x {
                parent[x] = parent[parent[x]];
                x = parent[x];
            }
            x
        };
        for i in 0..n {
            for j in (i + 1)..n {
                let mut touch = false;
                for pa in [sub[i][0], *sub[i].last().unwrap()] {
                    for pb in [sub[j][0], *sub[j].last().unwrap()] {
                        if (pa[0] - pb[0]).powi(2) + (pa[1] - pb[1]).powi(2) <= 0.205_f64.powi(2) {
                            touch = true;
                        }
                    }
                }
                if touch {
                    let ra = find(&mut parent, i);
                    let rb = find(&mut parent, j);
                    if ra != rb {
                        parent[ra.max(rb)] = ra.min(rb);
                    }
                }
            }
        }
        let mut groups: Vec<Vec<usize>> = vec![Vec::new(); n];
        for i in 0..n {
            let r = find(&mut parent, i);
            groups[r].push(i);
        }
        let mut bs: Vec<BBox> = groups
            .into_iter()
            .filter(|g| !g.is_empty())
            .map(|idxs| {
                let mut l = f64::INFINITY;
                let mut t = f64::INFINITY;
                let mut r = f64::NEG_INFINITY;
                let mut b = f64::NEG_INFINITY;
                for &k in &idxs {
                    for p in &sub[k] {
                        l = l.min(p[0]);
                        t = t.min(p[1]);
                        r = r.max(p[0]);
                        b = b.max(p[1]);
                    }
                }
                BBox {
                    idxs,
                    left: l,
                    top: t,
                    right: r,
                    bottom: b,
                }
            })
            .collect();
        bs.sort_by_key(|b| b.idxs[0]);
        bs
    };

    let insert_stub = |bs: &[BBox], seq: &mut Vec<usize>, st: usize| {
        let sb = &bs[st];
        let sx = 0.5 * (sb.left + sb.right);
        let sy = 0.5 * (sb.top + sb.bottom);
        let best_pos = seq
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| {
                let d2 = |ci: usize| {
                    let cb = &bs[ci];
                    let px = sx.clamp(cb.left, cb.right);
                    let py = sy.clamp(cb.top, cb.bottom);
                    (sx - px).powi(2) + (sy - py).powi(2)
                };
                d2(**a).total_cmp(&d2(**b))
            })
            .map(|(pos, _)| pos)
            .unwrap();
        seq.insert(best_pos + 1, st);
    };

    let verify_stub_slot = |bs: &[BBox], cores: &[usize], stubs: &[usize]| -> bool {
        let target: Vec<usize> = (0..bs.len()).collect();
        if stubs.is_empty() {
            return cores == target.as_slice();
        }
        if stubs.len() == 1 {
            let mut exp = cores.to_vec();
            insert_stub(bs, &mut exp, stubs[0]);
            return exp == target;
        }
        false
    };

    let check_tian_subcell = |sub: &[Vec<[f64; 2]>], match_only: bool, allow_stub: bool| -> bool {
        let bs = uf_batches(sub);
        if !(3..=6).contains(&bs.len()) {
            return false;
        }
        let mut c_left = f64::INFINITY;
        let mut c_top = f64::INFINITY;
        let mut c_right = f64::NEG_INFINITY;
        let mut c_bottom = f64::NEG_INFINITY;
        for b in &bs {
            c_left = c_left.min(b.left);
            c_top = c_top.min(b.top);
            c_right = c_right.max(b.right);
            c_bottom = c_bottom.max(b.bottom);
        }
        let cw = c_right - c_left;
        let ch = c_bottom - c_top;
        if !(c_left.is_finite()
            && c_top.is_finite()
            && c_right.is_finite()
            && c_bottom.is_finite()
            && cw.is_finite()
            && ch.is_finite()
            && cw >= 1.30
            && ch >= 1.30
            && ch >= 0.35 * cw
            && ch <= 2.40 * cw)
        {
            return false;
        }
        let mut stub_ids = Vec::new();
        let mut core_ids = Vec::new();
        for (i, b) in bs.iter().enumerate() {
            if b.right - b.left <= 0.14 * cw && b.bottom - b.top <= 0.08 * ch {
                stub_ids.push(i);
            } else {
                core_ids.push(i);
            }
        }
        if !allow_stub && !stub_ids.is_empty() {
            return false;
        }
        let stub_ok = stub_ids.len() <= 1
            && (3..=5).contains(&core_ids.len())
            && stub_ids.iter().all(|&st| {
                let sb = &bs[st];
                core_ids.iter().any(|&ci| {
                    let cb = &bs[ci];
                    sb.left <= cb.right + 0.10 * cw
                        && sb.right >= cb.left - 0.10 * cw
                        && sb.top <= cb.bottom + 0.09 * ch
                        && sb.bottom >= cb.top - 0.09 * ch
                })
            });
        if !stub_ok {
            return false;
        }

        let nbox = |i: usize| -> (f64, f64, f64, f64) {
            let b = &bs[i];
            (
                (b.left - c_left) / cw,
                (b.top - c_top) / ch,
                (b.right - c_left) / cw,
                (b.bottom - c_top) / ch,
            )
        };
        let is_finite_box = |b: (f64, f64, f64, f64)| {
            b.0.is_finite() && b.1.is_finite() && b.2.is_finite() && b.3.is_finite()
        };
        // `write_plotter_json` already outputs top-left mm (Y-down), matching `scan_frame`.
        let scan_frame = |fi: usize, fb: (f64, f64, f64, f64)| -> Option<(bool, bool, bool)> {
            let mut saw_pt = false;
            let mut has_ur = false;
            let mut has_lw = false;
            let mut has_bot_mid = false;
            for &si in &bs[fi].idxs {
                for p in &sub[si] {
                    let nx = (p[0] - c_left) / cw;
                    let ny = (p[1] - c_top) / ch;
                    if !(nx.is_finite() && ny.is_finite()) {
                        return None;
                    }
                    saw_pt = true;
                    if nx >= fb.2 - 0.18 && ny <= fb.1 + 0.24 {
                        has_ur = true;
                    }
                    if ny >= fb.1 + 0.22 && ny <= fb.3 - 0.14 && nx <= fb.0 + 0.16 {
                        has_lw = true;
                    }
                    if ny >= fb.3 - 0.14 && nx >= fb.0 + 0.30 && nx <= fb.2 - 0.30 {
                        has_bot_mid = true;
                    }
                }
            }
            if saw_pt {
                Some((has_ur, has_lw, has_bot_mid))
            } else {
                None
            }
        };

        let mut matches: Vec<Vec<usize>> = Vec::new();
        for &iv in &core_ids {
            let ivb = nbox(iv);
            let ivw = ivb.2 - ivb.0;
            let ivh = ivb.3 - ivb.1;
            let ivcx = 0.5 * (ivb.0 + ivb.2);
            if !(is_finite_box(ivb) && ivw <= 0.16 && ivh >= 0.48 && (0.34..=0.66).contains(&ivcx))
            {
                continue;
            }
            for &ih in &core_ids {
                if ih == iv {
                    continue;
                }
                let ihb = nbox(ih);
                let ihw = ihb.2 - ihb.0;
                let ihh = ihb.3 - ihb.1;
                let ihcy = 0.5 * (ihb.1 + ihb.3);
                if !(is_finite_box(ihb)
                    && ihw >= 0.45
                    && ihh <= 0.16
                    && ihb.0 <= ivcx - 0.12
                    && ihb.2 >= ivcx + 0.12
                    && ihcy >= ivb.1 + 0.15 * ivh
                    && ihcy <= ivb.3 - 0.15 * ivh)
                {
                    continue;
                }
                let rem: Vec<usize> = core_ids
                    .iter()
                    .copied()
                    .filter(|&i| i != iv && i != ih)
                    .collect();
                match rem.len() {
                    3 => {
                        for &bot in &rem {
                            let botb = nbox(bot);
                            let botw = botb.2 - botb.0;
                            let both = botb.3 - botb.1;
                            if !(is_finite_box(botb)
                                && botw >= 0.50
                                && both <= 0.18
                                && botb.1 >= ihb.3 + 0.08
                                && botb.0 <= ivcx - 0.12
                                && botb.2 >= ivcx + 0.12)
                            {
                                continue;
                            }
                            for &lv in &rem {
                                if lv == bot {
                                    continue;
                                }
                                let lvb = nbox(lv);
                                let lvw = lvb.2 - lvb.0;
                                let lvh = lvb.3 - lvb.1;
                                let Some(&hz) = rem.iter().find(|&&i| i != bot && i != lv) else {
                                    continue;
                                };
                                let hzb = nbox(hz);
                                if !(is_finite_box(lvb)
                                    && is_finite_box(hzb)
                                    && lvw <= 0.22
                                    && lvh >= 0.40
                                    && lvb.0 <= 0.22
                                    && lvb.3 >= botb.1 - 0.12
                                    && lvb.1 <= ihb.1 - 0.06
                                    && hzb.2 >= 0.78
                                    && hzb.0 <= lvb.2 + 0.14
                                    && hzb.3 - hzb.1 >= 0.40
                                    && hzb.1 <= ihb.1 - 0.06
                                    && hzb.3 >= botb.1 - 0.16
                                    && hzb.3 <= botb.3 + 0.14
                                    && botb.3 >= hzb.3 - 0.08
                                    && botb.2 >= hzb.2 - 0.24
                                    && ihb.0 >= lvb.0 - 0.06
                                    && ihb.2 <= hzb.2 + 0.06
                                    && ivcx >= lvb.2 + 0.12
                                    && ivcx <= hzb.2 - 0.12
                                    && ivb.1 <= hzb.1 + 0.16
                                    && ivb.3 >= botb.1 - 0.12)
                                {
                                    continue;
                                }
                                if !scan_frame(hz, hzb)
                                    .is_some_and(|(has_ur, has_lw, _)| has_ur && !has_lw)
                                {
                                    continue;
                                }
                                let prot_bot = ivb.3 >= botb.3 + 0.12;
                                let seq = if prot_bot {
                                    vec![lv, hz, ih, bot, iv]
                                } else {
                                    vec![lv, hz, ih, iv, bot]
                                };
                                matches.push(seq);
                            }
                        }
                    }
                    2 => {
                        for &first in &rem {
                            let Some(&second) = rem.iter().find(|&&i| i != first) else {
                                continue;
                            };
                            let fb = nbox(first);
                            let sb = nbox(second);
                            if !(is_finite_box(fb) && is_finite_box(sb)) {
                                continue;
                            }
                            if fb.2 - fb.0 <= 0.22
                                && fb.3 - fb.1 >= 0.40
                                && fb.0 <= 0.22
                                && fb.1 <= ihb.1 - 0.06
                                && fb.3 >= sb.3 - 0.14
                                && sb.2 >= 0.78
                                && sb.0 <= fb.2 + 0.14
                                && sb.3 - sb.1 >= 0.48
                                && sb.1 <= ihb.1 - 0.06
                                && sb.3 >= ihb.3 + 0.08
                                && ihb.0 >= fb.0 - 0.06
                                && ihb.2 <= sb.2 + 0.06
                                && ivcx >= fb.2 + 0.12
                                && ivcx <= sb.2 - 0.12
                                && ivb.1 <= sb.1 + 0.16
                                && ivb.3 >= sb.3 - 0.16
                                && scan_frame(second, sb) == Some((true, false, true))
                            {
                                matches.push(vec![first, second, ih, iv]);
                            }
                            if fb.0 <= 0.22
                                && fb.2 >= 0.78
                                && fb.3 - fb.1 >= 0.45
                                && fb.1 <= ihb.1 - 0.06
                                && sb.2 - sb.0 >= 0.50
                                && sb.3 - sb.1 <= 0.18
                                && sb.1 >= ihb.3 + 0.08
                                && sb.0 <= ivcx - 0.12
                                && sb.2 >= ivcx + 0.12
                                && sb.3 >= fb.3 - 0.08
                                && fb.3 >= sb.1 - 0.16
                                && fb.3 <= sb.3 + 0.14
                                && ihb.0 >= fb.0 - 0.06
                                && ihb.2 <= fb.2 + 0.06
                                && ivcx >= fb.0 + 0.22
                                && ivcx <= fb.2 - 0.12
                                && ivb.1 <= fb.1 + 0.16
                                && ivb.3 >= sb.1 - 0.12
                                && scan_frame(first, fb) == Some((true, true, false))
                            {
                                let prot_bot = ivb.3 >= sb.3 + 0.12;
                                let seq = if prot_bot {
                                    vec![first, ih, second, iv]
                                } else {
                                    vec![first, ih, iv, second]
                                };
                                matches.push(seq);
                            }
                        }
                    }
                    1 => {
                        let frame = rem[0];
                        let fb = nbox(frame);
                        if is_finite_box(fb)
                            && fb.0 <= 0.22
                            && fb.2 >= 0.78
                            && fb.3 - fb.1 >= 0.48
                            && fb.1 <= ihb.1 - 0.06
                            && fb.3 >= ihb.3 + 0.08
                            && ihb.0 >= fb.0 - 0.06
                            && ihb.2 <= fb.2 + 0.06
                            && ivcx >= fb.0 + 0.22
                            && ivcx <= fb.2 - 0.12
                            && ivb.1 <= fb.1 + 0.16
                            && ivb.3 >= fb.3 - 0.16
                            && scan_frame(frame, fb) == Some((true, true, true))
                        {
                            matches.push(vec![frame, ih, iv]);
                        }
                    }
                    _ => {}
                }
            }
        }
        if matches.len() != 1 {
            return false;
        }
        if match_only {
            return true;
        }
        let cores = matches.pop().unwrap();
        verify_stub_slot(&bs, &cores, &stub_ids)
    };

    let separable = |st: &[Vec<[f64; 2]>], start: usize, end: usize| -> bool {
        let mut cl = f64::INFINITY;
        let mut ct = f64::INFINITY;
        let mut cr = f64::NEG_INFINITY;
        let mut cb = f64::NEG_INFINITY;
        for s in &st[start..end] {
            for p in s {
                cl = cl.min(p[0]);
                ct = ct.min(p[1]);
                cr = cr.max(p[0]);
                cb = cb.max(p[1]);
            }
        }
        let cw = cr - cl;
        let ch = cb - ct;
        if !(cw.is_finite() && ch.is_finite() && cw > 0.0 && ch > 0.0) {
            return false;
        }
        let (x0, x1) = (cl - 0.04 * cw, cr + 0.04 * cw);
        let (y0, y1) = (ct - 0.04 * ch, cb + 0.04 * ch);
        for (i, s) in st.iter().enumerate() {
            if (start..end).contains(&i) {
                continue;
            }
            if s.iter()
                .any(|p| p[0] > x0 && p[0] < x1 && p[1] > y0 && p[1] < y1)
            {
                return false;
            }
        }
        true
    };

    let idx_of = |ch: char| -> usize { targets.iter().position(|&c| c == ch).unwrap() };

    let negs: Vec<char> =
        "日白百旧早明时晶目眼睡睛且助自具口回因国四西月朋服肚用同周肉丹册贝见页耳取聪非匪门问闭止正此是定足车舟石立矢牛生皿血甘王"
            .chars()
            .collect();
    assert_eq!(negs.len(), 60);

    type PosCase = (char, usize, usize, bool);
    let configs: &[(&str, f32, bool, &[PosCase])] = &[
        (
            "64_def",
            64.0,
            false,
            &[
                ('甲', 0, 6, true),
                ('油', 3, 8, false),
                ('迪', 0, 5, false),
                ('庙', 3, 9, true),
                ('蓄', 12, 17, false),
            ],
        ),
        (
            "80_def",
            80.0,
            false,
            &[
                ('田', 0, 5, false),
                ('由', 0, 5, false),
                ('甲', 0, 6, true),
                ('略', 0, 5, false),
                ('油', 3, 8, false),
                ('邮', 0, 6, true),
                ('抽', 4, 9, false),
                ('迪', 0, 7, true),
                ('届', 3, 8, false),
                ('庙', 4, 9, false),
            ],
        ),
        (
            "64_m14",
            64.0,
            true,
            &[
                ('田', 0, 6, true),
                ('由', 0, 6, false),
                ('申', 0, 5, false),
                ('甲', 0, 5, false),
                ('邮', 0, 5, false),
                ('迪', 0, 4, true),
                ('轴', 5, 11, true),
                ('钾', 5, 10, false),
            ],
        ),
        (
            "80_m14",
            80.0,
            true,
            &[
                ('由', 0, 5, false),
                ('申', 0, 5, true),
                ('细', 6, 10, false),
                ('鸭', 0, 4, false),
                ('富', 7, 12, false),
            ],
        ),
    ];

    for &(label, font_size, margin_14mm, positives) in configs {
        let pages = run_pages(text.clone(), font_size, 7, margin_14mm);
        for &(ch, start, end, allow_stub) in positives {
            let st = &pages[idx_of(ch)];
            assert!(
                check_tian_subcell(&st[start..end], false, allow_stub),
                "{ch} ({label}) slice {start}..{end} failed Rule 0a-27 order check"
            );
        }
        for &neg in &negs {
            let st = &pages[idx_of(neg)];
            if (3..=7).contains(&st.len()) {
                assert!(
                    !check_tian_subcell(st, true, true),
                    "{neg} ({label}) full glyph matched Rule 0a-27"
                );
            }
            for win_len in 3..=7 {
                if win_len > st.len() {
                    continue;
                }
                for start in 0..=(st.len() - win_len) {
                    let end = start + win_len;
                    if !separable(st, start, end) {
                        continue;
                    }
                    assert!(
                        !check_tian_subcell(&st[start..end], true, true),
                        "{neg} ({label}) separable window {start}..{end} matched Rule 0a-27"
                    );
                }
            }
        }
    }
}

#[test]
fn rule_0a28_zhui_compounds_real_font_order() {
    use handwriting_core::writerstudio::{Compensation, Mode, Options, generate};
    use handwriting_core::{
        Cancellation, FontBook, LayoutStyle, Limits, Parameters, RenderRequest,
    };
    use serde_json::Value;
    use std::path::Path;

    let font_path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/font_assets/霞鹜文楷.ttf");
    let font_bytes = std::fs::read(&font_path).expect("bundled LXGW WenKai font");
    let fonts = FontBook::new(&font_bytes, &[]).expect("load FontBook");

    let targets: Vec<char> = concat!(
        "隹难准谁推唯维集焦雄雌雕雁雅堆锥催携售雀霍雇滩摊瘫淮帷惟耀雏稚瞧礁樵憔鹤镌截翟戳",
        "住往佳主王玉丰生羊美善青责表麦素害非韭排罪辈悲耳取敢身射自目且直真具县言信仁什化作休体伯伸但位低伴佛拜看着差羞羡盖羔乍重"
    )
    .chars()
    .collect();
    assert_eq!(targets.len(), 100);
    let text = targets
        .iter()
        .map(char::to_string)
        .collect::<Vec<_>>()
        .join("\n---\n");

    let run_pages =
        |text: String, font_size: f32, seed: u64, margin_14mm: bool| -> Vec<Vec<Vec<[f64; 2]>>> {
            let params = if margin_14mm {
                let scale = 1036.0f32 / 1000.0;
                Parameters {
                    width: Some(1036),
                    height: Some(420),
                    font_size: font_size * scale,
                    line_spacing: (font_size * 1.9).round() * scale,
                    left_margin: 98.0,
                    right_margin: 98.0,
                    top_margin: 98.0,
                    bottom_margin: 98.0,
                    layout_style: LayoutStyle::Homework,
                    strikethrough_probability: 0.0,
                    seed,
                    preview: false,
                    ..Parameters::default()
                }
            } else {
                Parameters {
                    width: Some(1000),
                    height: Some(405),
                    font_size,
                    line_spacing: (font_size * 1.9).round(),
                    layout_style: LayoutStyle::Homework,
                    strikethrough_probability: 0.0,
                    seed,
                    preview: false,
                    ..Parameters::default()
                }
            };
            let options = Options {
                width_mm: 148.0,
                pen_mm: 0.35,
                compensation: Compensation::Off,
                mode: Mode::Hybrid,
                dot_dab: false,
                page: None,
            };
            let req = RenderRequest {
                text,
                params,
                fonts: fonts.clone(),
                limits: Limits::default(),
                background: None,
                extra_backgrounds: Vec::new(),
            };
            let book = generate(&req, options, &Cancellation::default(), |_| Ok(())).unwrap();
            let mut buf = Vec::new();
            book.write_plotter_json(&mut buf, &Cancellation::default())
                .unwrap();
            let json: Value = serde_json::from_slice(&buf).unwrap();
            json["pages"]
                .as_array()
                .unwrap()
                .iter()
                .map(|pg| {
                    let mut out = Vec::new();
                    for blk in pg["blocks"].as_array().unwrap() {
                        for st in blk["strokes"].as_array().unwrap() {
                            if st["kind"].as_str() == Some("extra") {
                                continue;
                            }
                            let pts: Vec<[f64; 2]> = st["pts"]
                                .as_array()
                                .unwrap()
                                .iter()
                                .map(|p| [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()])
                                .collect();
                            if pts.len() >= 2 {
                                out.push(pts);
                            }
                        }
                    }
                    out
                })
                .collect()
        };

    struct BBox {
        idxs: Vec<usize>,
        left: f64,
        top: f64,
        right: f64,
        bottom: f64,
    }

    let uf_batches = |sub: &[Vec<[f64; 2]>]| -> Vec<BBox> {
        let n = sub.len();
        let mut parent: Vec<usize> = (0..n).collect();
        let find = |parent: &mut [usize], mut x: usize| {
            while parent[x] != x {
                parent[x] = parent[parent[x]];
                x = parent[x];
            }
            x
        };
        for i in 0..n {
            for j in (i + 1)..n {
                let mut touch = false;
                for pa in [sub[i][0], *sub[i].last().unwrap()] {
                    for pb in [sub[j][0], *sub[j].last().unwrap()] {
                        if (pa[0] - pb[0]).powi(2) + (pa[1] - pb[1]).powi(2) <= 0.205_f64.powi(2) {
                            touch = true;
                        }
                    }
                }
                if touch {
                    let ra = find(&mut parent, i);
                    let rb = find(&mut parent, j);
                    if ra != rb {
                        parent[ra.max(rb)] = ra.min(rb);
                    }
                }
            }
        }
        let mut groups: Vec<Vec<usize>> = vec![Vec::new(); n];
        for i in 0..n {
            let r = find(&mut parent, i);
            groups[r].push(i);
        }
        let mut bs: Vec<BBox> = groups
            .into_iter()
            .filter(|g| !g.is_empty())
            .map(|idxs| {
                let mut l = f64::INFINITY;
                let mut t = f64::INFINITY;
                let mut r = f64::NEG_INFINITY;
                let mut b = f64::NEG_INFINITY;
                for &k in &idxs {
                    for p in &sub[k] {
                        l = l.min(p[0]);
                        t = t.min(p[1]);
                        r = r.max(p[0]);
                        b = b.max(p[1]);
                    }
                }
                BBox {
                    idxs,
                    left: l,
                    top: t,
                    right: r,
                    bottom: b,
                }
            })
            .collect();
        bs.sort_by_key(|b| b.idxs[0]);
        bs
    };

    let insert_stub = |bs: &[BBox], seq: &mut Vec<usize>, st: usize| {
        let sb = &bs[st];
        let sx = 0.5 * (sb.left + sb.right);
        let sy = 0.5 * (sb.top + sb.bottom);
        let best_pos = seq
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| {
                let d2 = |ci: usize| {
                    let cb = &bs[ci];
                    let px = sx.clamp(cb.left, cb.right);
                    let py = sy.clamp(cb.top, cb.bottom);
                    (sx - px).powi(2) + (sy - py).powi(2)
                };
                d2(**a).total_cmp(&d2(**b))
            })
            .map(|(pos, _)| pos)
            .unwrap();
        seq.insert(best_pos + 1, st);
    };

    let verify_stub_slot = |bs: &[BBox], cores: &[usize], stubs: &[usize]| -> bool {
        let target: Vec<usize> = (0..bs.len()).collect();
        if stubs.is_empty() {
            return cores == target.as_slice();
        }
        if stubs.len() == 1 {
            let mut exp = cores.to_vec();
            insert_stub(bs, &mut exp, stubs[0]);
            return exp == target;
        }
        false
    };

    let check_zhui_subcell = |sub: &[Vec<[f64; 2]>], match_only: bool, allow_stub: bool| -> bool {
        let bs = uf_batches(sub);
        if !(6..=9).contains(&bs.len()) {
            return false;
        }
        let mut c_left = f64::INFINITY;
        let mut c_top = f64::INFINITY;
        let mut c_right = f64::NEG_INFINITY;
        let mut c_bottom = f64::NEG_INFINITY;
        for b in &bs {
            c_left = c_left.min(b.left);
            c_top = c_top.min(b.top);
            c_right = c_right.max(b.right);
            c_bottom = c_bottom.max(b.bottom);
        }
        let cw = c_right - c_left;
        let ch = c_bottom - c_top;
        if !(c_left.is_finite()
            && c_top.is_finite()
            && c_right.is_finite()
            && c_bottom.is_finite()
            && cw.is_finite()
            && ch.is_finite()
            && cw >= 1.50
            && ch >= 1.50
            && ch >= 0.40 * cw
            && ch <= 2.40 * cw)
        {
            return false;
        }
        let mut stub_ids = Vec::new();
        let mut core_ids = Vec::new();
        for (i, b) in bs.iter().enumerate() {
            if b.right - b.left <= 0.12 * cw && b.bottom - b.top <= 0.06 * ch {
                stub_ids.push(i);
            } else {
                core_ids.push(i);
            }
        }
        if !allow_stub && !stub_ids.is_empty() {
            return false;
        }
        let stub_ok = stub_ids.len() <= 1
            && (6..=8).contains(&core_ids.len())
            && stub_ids.iter().all(|&st| {
                let sb = &bs[st];
                core_ids.iter().any(|&ci| {
                    let cb = &bs[ci];
                    sb.left <= cb.right + 0.10 * cw
                        && sb.right >= cb.left - 0.10 * cw
                        && sb.top <= cb.bottom + 0.09 * ch
                        && sb.bottom >= cb.top - 0.09 * ch
                })
            });
        if !stub_ok {
            return false;
        }

        let nbox = |i: usize| -> (f64, f64, f64, f64) {
            let b = &bs[i];
            (
                (b.left - c_left) / cw,
                (b.top - c_top) / ch,
                (b.right - c_left) / cw,
                (b.bottom - c_top) / ch,
            )
        };
        let is_finite_box = |b: (f64, f64, f64, f64)| {
            b.0.is_finite() && b.1.is_finite() && b.2.is_finite() && b.3.is_finite()
        };
        // `write_plotter_json` outputs top-left mm (Y-down) directly.
        let nends = |i: usize| -> Option<([f64; 2], [f64; 2])> {
            let first_si = *bs[i].idxs.first()?;
            let last_si = *bs[i].idxs.last()?;
            let p0 = *sub[first_si].first()?;
            let p1 = *sub[last_si].last()?;
            let n0 = [(p0[0] - c_left) / cw, (p0[1] - c_top) / ch];
            let n1 = [(p1[0] - c_left) / cw, (p1[1] - c_top) / ch];
            if n0[0].is_finite() && n0[1].is_finite() && n1[0].is_finite() && n1[1].is_finite() {
                Some((n0, n1))
            } else {
                None
            }
        };
        let has_low_stem_near = |i: usize, min_ny: f64, target_nx: f64| -> bool {
            let mut found = false;
            for &si in &bs[i].idxs {
                for p in &sub[si] {
                    let nx = (p[0] - c_left) / cw;
                    let ny = (p[1] - c_top) / ch;
                    if !(nx.is_finite() && ny.is_finite()) {
                        return false;
                    }
                    if ny >= min_ny && (nx - target_nx).abs() <= 0.14 {
                        found = true;
                    }
                }
            }
            found
        };

        let mut matches: Vec<Vec<usize>> = Vec::new();
        for &cv in &core_ids {
            let cvb = nbox(cv);
            let Some((cv0, cv1)) = nends(cv) else {
                continue;
            };
            let cvw = cvb.2 - cvb.0;
            let cvh = cvb.3 - cvb.1;
            let cvcx = 0.5 * (cvb.0 + cvb.2);
            let cv_dy = cv1[1] - cv0[1];
            let cv_dx = (cv1[0] - cv0[0]).abs();
            if !(is_finite_box(cvb)
                && cvw <= 0.25
                && cvh >= 0.42
                && (0.36..=0.84).contains(&cvcx)
                && cv_dy >= 0.38
                && cv_dx <= 0.36 * cv_dy)
            {
                continue;
            }
            let mut rungs: Vec<usize> = core_ids
                .iter()
                .copied()
                .filter(|&hi| {
                    if hi == cv {
                        return false;
                    }
                    let hb = nbox(hi);
                    let Some((h0, h1p)) = nends(hi) else {
                        return false;
                    };
                    let hw = hb.2 - hb.0;
                    let hh = hb.3 - hb.1;
                    is_finite_box(hb)
                        && hw >= 0.32
                        && hh <= 0.25
                        && hw >= 1.7 * hh
                        && h1p[0] >= h0[0] + 0.26
                        && hb.0 <= cvcx - 0.08
                        && hb.2 >= cvcx + 0.08
                        && hb.2 >= 0.72
                })
                .collect();
            if rungs.len() != 4 {
                continue;
            }
            rungs.sort_by(|&a, &b| {
                let ba = nbox(a);
                let bb = nbox(b);
                (0.5 * (ba.1 + ba.3)).total_cmp(&(0.5 * (bb.1 + bb.3)))
            });
            let (h1, h2, h3, h4) = (rungs[0], rungs[1], rungs[2], rungs[3]);
            let (b1, b2, b3, b4) = (nbox(h1), nbox(h2), nbox(h3), nbox(h4));
            let y1 = 0.5 * (b1.1 + b1.3);
            let y2 = 0.5 * (b2.1 + b2.3);
            let y3 = 0.5 * (b3.1 + b3.3);
            let y4 = 0.5 * (b4.1 + b4.3);
            if !(b1.3 - b1.1 <= 0.16
                && b3.3 - b3.1 <= 0.16
                && b4.3 - b4.1 <= 0.16
                && b1.1 <= 0.34
                && (0.12..=0.36).contains(&y1)
                && y2 >= y1 + 0.09
                && y3 >= y2 + 0.09
                && y4 >= y3 + 0.09
                && y4 >= 0.72
                && cvb.1 <= b1.3 + 0.05
                && cvb.3 >= b4.1 - 0.08
                && cvb.3 <= b4.3 + 0.08
                && b4.2 >= 0.86
                && b4.2 >= b2.2 - 0.05
                && b4.2 >= b3.2 - 0.05)
            {
                continue;
            }

            let rem: Vec<usize> = core_ids
                .iter()
                .copied()
                .filter(|&i| i != cv && !rungs.contains(&i))
                .collect();
            let is_td = |ti: usize| -> bool {
                let tb = nbox(ti);
                let tw = tb.2 - tb.0;
                let th = tb.3 - tb.1;
                let tcx = 0.5 * (tb.0 + tb.2);
                is_finite_box(tb)
                    && nends(ti).is_some()
                    && tw <= 0.24
                    && th <= 0.30
                    && tb.1 <= b1.1 - 0.04
                    && tb.3 <= b1.3 + 0.06
                    && (tcx - cvcx).abs() <= 0.18
                    && cvb.1 >= b1.1 - 0.06
            };
            let is_lp_lv = |lp: usize, lv: usize| -> bool {
                let lpb = nbox(lp);
                let lvb = nbox(lv);
                let (Some((lp0, lp1)), Some((lv0, lv1))) = (nends(lp), nends(lv)) else {
                    return false;
                };
                let (lpt, lpbot) = if lp0[1] <= lp1[1] {
                    (lp0, lp1)
                } else {
                    (lp1, lp0)
                };
                let lvw = lvb.2 - lvb.0;
                let lvh = lvb.3 - lvb.1;
                let lv_dy = lv1[1] - lv0[1];
                let lv_dx = (lv1[0] - lv0[0]).abs();
                is_finite_box(lpb)
                    && is_finite_box(lvb)
                    && lpb.0 <= 0.12
                    && lpb.1 <= b1.1 - 0.04
                    && lpb.3 >= b1.1 + 0.04
                    && lpb.3 <= 0.84
                    && lpb.2 >= lvb.0 - 0.04
                    && lpb.2 <= cvcx + 0.08
                    && lpt[0] >= lpbot[0] + 0.10
                    && lvw <= 0.20
                    && lvh >= 0.38
                    && lvb.0 >= 0.04
                    && lvb.2 <= cvcx - 0.10
                    && lvb.1 >= lpb.1 + 0.12
                    && lvb.1 <= b2.3 + 0.06
                    && lvb.3 >= b4.1 - 0.05
                    && lv_dy >= 0.34
                    && lv_dx <= 0.35 * lv_dy
                    && [b1, b2, b3, b4]
                        .iter()
                        .all(|b| b.0 >= lvb.0 - 0.10 && b.0 <= lvb.2 + 0.16)
            };
            let is_ren = |ren: usize| -> bool {
                let rb = nbox(ren);
                let Some((r0, r1)) = nends(ren) else {
                    return false;
                };
                let (rt, rbot) = if r0[1] <= r1[1] { (r0, r1) } else { (r1, r0) };
                let rw = rb.2 - rb.0;
                let rh = rb.3 - rb.1;
                is_finite_box(rb)
                    && rb.0 <= 0.16
                    && rb.1 <= b1.1 - 0.06
                    && rb.3 >= b4.1 - 0.05
                    && (0.12..=0.42).contains(&rw)
                    && rh >= 0.72
                    && rb.2 <= cvcx - 0.08
                    && b4.0 <= rb.0 + 0.28
                    && rt[0] >= rbot[0] + 0.06
                    && has_low_stem_near(ren, b3.3, b4.0)
                    && [b1, b2, b3, b4]
                        .iter()
                        .all(|b| b.0 >= rb.0 + 0.02 && b.0 <= rb.2 + 0.14)
            };

            match rem.len() {
                1 => {
                    let ren = rem[0];
                    if is_ren(ren) {
                        matches.push(vec![ren, h1, h2, h3, cv, h4]);
                    }
                }
                2 => {
                    for (lp, lv) in [(rem[0], rem[1]), (rem[1], rem[0])] {
                        if is_lp_lv(lp, lv) {
                            matches.push(vec![lp, lv, h1, h2, h3, cv, h4]);
                        }
                    }
                    for (ren, td) in [(rem[0], rem[1]), (rem[1], rem[0])] {
                        if is_ren(ren) && is_td(td) {
                            matches.push(vec![ren, td, h1, h2, h3, cv, h4]);
                        }
                    }
                }
                3 => {
                    for &td in &rem {
                        if !is_td(td) {
                            continue;
                        }
                        let others: Vec<usize> = rem.iter().copied().filter(|&i| i != td).collect();
                        for (lp, lv) in [(others[0], others[1]), (others[1], others[0])] {
                            if is_lp_lv(lp, lv) {
                                matches.push(vec![lp, lv, td, h1, h2, h3, cv, h4]);
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        if matches.len() != 1 {
            return false;
        }
        if match_only {
            return true;
        }
        let cores = matches.pop().unwrap();
        verify_stub_slot(&bs, &cores, &stub_ids)
    };

    let separable = |st: &[Vec<[f64; 2]>], start: usize, end: usize| -> bool {
        let mut cl = f64::INFINITY;
        let mut ct = f64::INFINITY;
        let mut cr = f64::NEG_INFINITY;
        let mut cb = f64::NEG_INFINITY;
        for s in &st[start..end] {
            for p in s {
                cl = cl.min(p[0]);
                ct = ct.min(p[1]);
                cr = cr.max(p[0]);
                cb = cb.max(p[1]);
            }
        }
        let cw = cr - cl;
        let ch = cb - ct;
        if !(cw.is_finite() && ch.is_finite() && cw > 0.0 && ch > 0.0) {
            return false;
        }
        let (x0, x1) = (cl - 0.04 * cw, cr + 0.04 * cw);
        let (y0, y1) = (ct - 0.04 * ch, cb + 0.04 * ch);
        for (i, s) in st.iter().enumerate() {
            if (start..end).contains(&i) {
                continue;
            }
            if s.iter()
                .any(|p| p[0] > x0 && p[0] < x1 && p[1] > y0 && p[1] < y1)
            {
                return false;
            }
        }
        true
    };

    let idx_of = |ch: char| -> usize { targets.iter().position(|&c| c == ch).unwrap() };

    let negs: Vec<char> =
        "住往佳主王玉丰生羊美善青责表麦素害非韭排罪辈悲耳取敢身射自目且直真具县言信仁什化作休体伯伸但位低伴佛拜看着差羞羡盖羔乍重"
            .chars()
            .collect();
    assert_eq!(negs.len(), 60);

    type PosCase = (char, usize, usize, bool);
    let configs: &[(&str, f32, bool, &[PosCase])] = &[
        (
            "64_def",
            64.0,
            false,
            &[
                ('难', 3, 10, false),
                ('准', 2, 9, false),
                ('谁', 4, 11, false),
                ('推', 3, 11, false),
                ('唯', 2, 9, false),
                ('维', 4, 11, false),
                ('焦', 0, 7, false),
                ('雄', 4, 11, false),
                ('雕', 7, 13, false),
                ('雅', 6, 12, false),
                ('锥', 6, 13, false),
                ('摊', 6, 13, false),
                ('瘫', 7, 14, false),
                ('淮', 2, 9, false),
                ('帷', 4, 11, false),
                ('雏', 4, 11, false),
                ('截', 4, 11, false),
            ],
        ),
        (
            "80_def",
            80.0,
            false,
            &[
                ('难', 3, 10, false),
                ('准', 2, 9, false),
                ('推', 4, 11, false),
                ('唯', 4, 11, false),
                ('维', 5, 12, false),
                ('焦', 0, 7, false),
                ('雕', 8, 15, false),
                ('雁', 4, 11, false),
                ('雅', 5, 12, false),
                ('堆', 3, 10, false),
                ('锥', 6, 13, false),
                ('售', 0, 7, false),
                ('雇', 4, 11, false),
                ('滩', 7, 13, false),
                ('帷', 3, 10, false),
                ('惟', 2, 9, false),
                ('耀', 10, 17, false),
                ('雏', 5, 12, false),
                ('稚', 5, 12, false),
                ('翟', 7, 14, false),
            ],
        ),
        (
            "64_m14",
            64.0,
            true,
            &[
                ('难', 3, 10, false),
                ('准', 2, 9, false),
                ('谁', 3, 10, false),
                ('推', 3, 10, false),
                ('唯', 4, 11, false),
                ('雄', 4, 11, false),
                ('雌', 8, 14, false),
                ('雕', 8, 15, false),
                ('雁', 4, 11, false),
                ('雅', 5, 12, false),
                ('淮', 3, 10, false),
                ('帷', 3, 10, false),
                ('惟', 3, 10, false),
                ('稚', 6, 13, false),
            ],
        ),
        (
            "80_m14",
            80.0,
            true,
            &[
                ('隹', 0, 7, false),
                ('难', 3, 10, false),
                ('准', 2, 9, false),
                ('推', 4, 11, false),
                ('唯', 3, 10, false),
                ('维', 6, 13, false),
                ('雄', 5, 12, false),
                ('雌', 6, 13, false),
                ('堆', 3, 10, false),
                ('锥', 7, 13, false),
                ('霍', 9, 16, false),
                ('雇', 4, 11, false),
                ('淮', 2, 9, false),
                ('帷', 3, 10, false),
                ('雏', 6, 13, false),
            ],
        ),
    ];

    for &(label, font_size, margin_14mm, positives) in configs {
        let pages = run_pages(text.clone(), font_size, 7, margin_14mm);
        for &(ch, start, end, allow_stub) in positives {
            let st = &pages[idx_of(ch)];
            assert!(
                check_zhui_subcell(&st[start..end], false, allow_stub),
                "{ch} ({label}) slice {start}..{end} failed Rule 0a-28 order check"
            );
        }
        for &neg in &negs {
            let st = &pages[idx_of(neg)];
            if (6..=10).contains(&st.len()) {
                assert!(
                    !check_zhui_subcell(st, true, true),
                    "{neg} ({label}) full glyph matched Rule 0a-28"
                );
            }
            for win_len in 6..=10 {
                if win_len > st.len() {
                    continue;
                }
                for start in 0..=(st.len() - win_len) {
                    let end = start + win_len;
                    if !separable(st, start, end) {
                        continue;
                    }
                    assert!(
                        !check_zhui_subcell(&st[start..end], true, true),
                        "{neg} ({label}) separable window {start}..{end} matched Rule 0a-28"
                    );
                }
            }
        }
    }
}

#[test]
fn rule_0a29_gen_liang_compounds_real_font_order() {
    use handwriting_core::writerstudio::{Compensation, Mode, Options, generate};
    use handwriting_core::{
        Cancellation, FontBook, LayoutStyle, Limits, Parameters, RenderRequest,
    };
    use serde_json::Value;
    use std::path::Path;

    let font_path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/font_assets/霞鹜文楷.ttf");
    let font_bytes = std::fs::read(&font_path).expect("bundled LXGW WenKai font");
    let fonts = FontBook::new(&font_bytes, &[]).expect("load FontBook");

    let targets: Vec<char> = concat!(
        "艮很狠恨根跟眼银限艰退腿褪恳垦垠龈痕哏良朗郎浪粮娘狼酿廊琅榔踉阆稂即既食饭饮饱馆",
        "目日白百口回因国四西田由申甲月朋服肚用同周肉丹册贝见页耳取聪非匪门问闭止正此是定足车舟石立矢牛生皿血甘王己已巳民叉又反皮"
    )
    .chars()
    .collect();
    assert_eq!(targets.len(), 100);
    let text = targets
        .iter()
        .map(char::to_string)
        .collect::<Vec<_>>()
        .join("\n---\n");

    let run_pages =
        |text: String, font_size: f32, seed: u64, margin_14mm: bool| -> Vec<Vec<Vec<[f64; 2]>>> {
            let params = if margin_14mm {
                let scale = 1036.0f32 / 1000.0;
                Parameters {
                    width: Some(1036),
                    height: Some(420),
                    font_size: font_size * scale,
                    line_spacing: (font_size * 1.9).round() * scale,
                    left_margin: 98.0,
                    right_margin: 98.0,
                    top_margin: 98.0,
                    bottom_margin: 98.0,
                    layout_style: LayoutStyle::Homework,
                    strikethrough_probability: 0.0,
                    seed,
                    preview: false,
                    ..Parameters::default()
                }
            } else {
                Parameters {
                    width: Some(1000),
                    height: Some(405),
                    font_size,
                    line_spacing: (font_size * 1.9).round(),
                    layout_style: LayoutStyle::Homework,
                    strikethrough_probability: 0.0,
                    seed,
                    preview: false,
                    ..Parameters::default()
                }
            };
            let options = Options {
                width_mm: 148.0,
                pen_mm: 0.35,
                compensation: Compensation::Off,
                mode: Mode::Hybrid,
                dot_dab: false,
                page: None,
            };
            let req = RenderRequest {
                text,
                params,
                fonts: fonts.clone(),
                limits: Limits::default(),
                background: None,
                extra_backgrounds: Vec::new(),
            };
            let book = generate(&req, options, &Cancellation::default(), |_| Ok(())).unwrap();
            let mut buf = Vec::new();
            book.write_plotter_json(&mut buf, &Cancellation::default())
                .unwrap();
            let json: Value = serde_json::from_slice(&buf).unwrap();
            json["pages"]
                .as_array()
                .unwrap()
                .iter()
                .map(|pg| {
                    let mut out = Vec::new();
                    for blk in pg["blocks"].as_array().unwrap() {
                        for st in blk["strokes"].as_array().unwrap() {
                            if st["kind"].as_str() == Some("extra") {
                                continue;
                            }
                            let pts: Vec<[f64; 2]> = st["pts"]
                                .as_array()
                                .unwrap()
                                .iter()
                                .map(|p| [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()])
                                .collect();
                            if pts.len() >= 2 {
                                out.push(pts);
                            }
                        }
                    }
                    out
                })
                .collect()
        };

    struct BBox {
        idxs: Vec<usize>,
        left: f64,
        top: f64,
        right: f64,
        bottom: f64,
    }

    let uf_batches = |sub: &[Vec<[f64; 2]>]| -> Vec<BBox> {
        let n = sub.len();
        let mut parent: Vec<usize> = (0..n).collect();
        let find = |parent: &mut [usize], mut x: usize| {
            while parent[x] != x {
                parent[x] = parent[parent[x]];
                x = parent[x];
            }
            x
        };
        for i in 0..n {
            for j in (i + 1)..n {
                let mut touch = false;
                for pa in [sub[i][0], *sub[i].last().unwrap()] {
                    for pb in [sub[j][0], *sub[j].last().unwrap()] {
                        if (pa[0] - pb[0]).powi(2) + (pa[1] - pb[1]).powi(2) <= 0.205_f64.powi(2) {
                            touch = true;
                        }
                    }
                }
                if touch {
                    let ra = find(&mut parent, i);
                    let rb = find(&mut parent, j);
                    if ra != rb {
                        parent[ra.max(rb)] = ra.min(rb);
                    }
                }
            }
        }
        let mut groups: Vec<Vec<usize>> = vec![Vec::new(); n];
        for i in 0..n {
            let r = find(&mut parent, i);
            groups[r].push(i);
        }
        let mut bs: Vec<BBox> = groups
            .into_iter()
            .filter(|g| !g.is_empty())
            .map(|idxs| {
                let mut left = f64::INFINITY;
                let mut top = f64::INFINITY;
                let mut right = f64::NEG_INFINITY;
                let mut bottom = f64::NEG_INFINITY;
                for &si in &idxs {
                    for p in &sub[si] {
                        left = left.min(p[0]);
                        top = top.min(p[1]);
                        right = right.max(p[0]);
                        bottom = bottom.max(p[1]);
                    }
                }
                BBox {
                    idxs,
                    left,
                    top,
                    right,
                    bottom,
                }
            })
            .collect();
        bs.sort_by_key(|b| *b.idxs.iter().min().unwrap());
        bs
    };

    let separable = |all: &[Vec<[f64; 2]>], start: usize, end: usize| -> bool {
        let in_group = |i: usize| i >= start && i < end;
        for i in 0..all.len() {
            if !in_group(i) {
                continue;
            }
            for j in 0..all.len() {
                if in_group(j) {
                    continue;
                }
                for pa in [all[i][0], *all[i].last().unwrap()] {
                    for pb in [all[j][0], *all[j].last().unwrap()] {
                        if (pa[0] - pb[0]).powi(2) + (pa[1] - pb[1]).powi(2) <= 0.205_f64.powi(2) {
                            return false;
                        }
                    }
                }
            }
        }
        true
    };

    // 1:1 mirror of `try_rule_0a29_gen_liang` operating on Y-down plotter JSON coordinates.
    let check_gen_liang_subcell = |sub: &[Vec<[f64; 2]>],
                                   allow_any_order: bool,
                                   allow_stub: bool|
     -> bool {
        let cell = uf_batches(sub);
        if !(5..=10).contains(&cell.len()) {
            return false;
        }
        let mut c_left = f64::INFINITY;
        let mut c_top = f64::INFINITY;
        let mut c_right = f64::NEG_INFINITY;
        let mut c_bottom = f64::NEG_INFINITY;
        for b in &cell {
            c_left = c_left.min(b.left);
            c_top = c_top.min(b.top);
            c_right = c_right.max(b.right);
            c_bottom = c_bottom.max(b.bottom);
        }
        let cw = c_right - c_left;
        let ch = c_bottom - c_top;
        if !(c_left.is_finite()
            && c_top.is_finite()
            && c_right.is_finite()
            && c_bottom.is_finite()
            && cw.is_finite()
            && ch.is_finite()
            && cw >= 1.50
            && ch >= 1.50
            && ch >= 0.55 * cw
            && ch <= 2.60 * cw)
        {
            return false;
        }
        let mut stub_ids = Vec::new();
        let mut core_ids = Vec::new();
        for (i, b) in cell.iter().enumerate() {
            if (b.right - b.left) <= 0.12 * cw && (b.bottom - b.top) <= 0.06 * ch {
                stub_ids.push(i);
            } else {
                core_ids.push(i);
            }
        }
        if !allow_stub && !stub_ids.is_empty() {
            return false;
        }
        let stub_ok = stub_ids.len() <= 1
            && (5..=9).contains(&core_ids.len())
            && stub_ids.iter().all(|&st| {
                let sb = &cell[st];
                core_ids.iter().any(|&ci| {
                    let cb = &cell[ci];
                    sb.left <= cb.right + 0.10 * cw
                        && sb.right >= cb.left - 0.10 * cw
                        && sb.top <= cb.bottom + 0.09 * ch
                        && sb.bottom >= cb.top - 0.09 * ch
                })
            });
        if !stub_ok {
            return false;
        }

        let nbox = |i: usize| -> (f64, f64, f64, f64) {
            let b = &cell[i];
            (
                (b.left - c_left) / cw,
                (b.top - c_top) / ch,
                (b.right - c_left) / cw,
                (b.bottom - c_top) / ch,
            )
        };
        let is_finite_box = |b: (f64, f64, f64, f64)| {
            b.0.is_finite() && b.1.is_finite() && b.2.is_finite() && b.3.is_finite()
        };
        let nends = |i: usize| -> Option<([f64; 2], [f64; 2])> {
            let first_si = *cell[i].idxs.first()?;
            let last_si = *cell[i].idxs.last()?;
            let p0 = *sub[first_si].first()?;
            let p1 = *sub[last_si].last()?;
            let n0 = [(p0[0] - c_left) / cw, (p0[1] - c_top) / ch];
            let n1 = [(p1[0] - c_left) / cw, (p1[1] - c_top) / ch];
            if n0[0].is_finite() && n0[1].is_finite() && n1[0].is_finite() && n1[1].is_finite() {
                Some((n0, n1))
            } else {
                None
            }
        };
        let scan_walls = |i: usize, b: (f64, f64, f64, f64)| -> Option<(bool, bool, bool)> {
            let bw = b.2 - b.0;
            let bh = b.3 - b.1;
            if !(is_finite_box(b) && bw > 0.0 && bh > 0.0) {
                return None;
            }
            let (mut top_min_x, mut top_max_x) = (f64::INFINITY, f64::NEG_INFINITY);
            let (mut rt_min_y, mut rt_max_y) = (f64::INFINITY, f64::NEG_INFINITY);
            let (mut bot_min_x, mut bot_max_x) = (f64::INFINITY, f64::NEG_INFINITY);
            let mut saw = false;
            for &si in &cell[i].idxs {
                for p in &sub[si] {
                    let nx = (p[0] - c_left) / cw;
                    let ny = (p[1] - c_top) / ch;
                    if !(nx.is_finite() && ny.is_finite()) {
                        return None;
                    }
                    saw = true;
                    if ny <= b.1 + 0.25 * bh {
                        top_min_x = top_min_x.min(nx);
                        top_max_x = top_max_x.max(nx);
                    }
                    if nx >= b.2 - 0.25 * bw {
                        rt_min_y = rt_min_y.min(ny);
                        rt_max_y = rt_max_y.max(ny);
                    }
                    if ny >= b.3 - 0.24 * bh {
                        bot_min_x = bot_min_x.min(nx);
                        bot_max_x = bot_max_x.max(nx);
                    }
                }
            }
            if !saw {
                return None;
            }
            let top_ok = top_min_x.is_finite()
                && top_max_x.is_finite()
                && top_max_x - top_min_x >= 0.55 * bw;
            let rt_ok =
                rt_min_y.is_finite() && rt_max_y.is_finite() && rt_max_y - rt_min_y >= 0.50 * bh;
            let bot_ok = bot_min_x.is_finite()
                && bot_max_x.is_finite()
                && bot_max_x - bot_min_x >= 0.52 * bw;
            Some((top_ok, rt_ok, bot_ok))
        };

        let mut matches: Vec<Vec<usize>> = Vec::new();
        for &ti in &core_ids {
            let tib = nbox(ti);
            let Some((t0, t1)) = nends(ti) else {
                continue;
            };
            let (tl, tr) = if t0[0] <= t1[0] { (t0, t1) } else { (t1, t0) };
            if !(is_finite_box(tib)
                && tib.0 <= 0.26
                && tib.2 <= 0.85
                && tib.1 >= 0.65
                && tib.3 >= 0.78
                && (tib.3 - tib.1) <= 0.32
                && tr[0] >= tl[0] + 0.26
                && tl[1] >= tr[1] + 0.05
                && tl[1] - tr[1] <= 0.34)
            {
                continue;
            }
            for &lv in &core_ids {
                if lv == ti {
                    continue;
                }
                let lvb = nbox(lv);
                let Some((lv0, lv1)) = nends(lv) else {
                    continue;
                };
                let (lvt, lvbot) = if lv0[1] <= lv1[1] {
                    (lv0, lv1)
                } else {
                    (lv1, lv0)
                };
                let lvw = lvb.2 - lvb.0;
                let lvh = lvb.3 - lvb.1;
                let lv_dy = lvbot[1] - lvt[1];
                let lv_dx = (lvbot[0] - lvt[0]).abs();
                if !(is_finite_box(lvb)
                    && lvw <= 0.28
                    && lvh >= 0.46
                    && lvb.0 <= 0.34
                    && lvb.2 <= 0.46
                    && lvb.1 <= 0.36
                    && lvb.3 >= tib.1 - 0.14
                    && lvb.3 <= tib.3 + 0.14
                    && lv_dy >= 0.42
                    && lv_dx <= 0.36 * lv_dy
                    && tib.0 <= lvb.2 + 0.18
                    && lvb.0 <= tib.0 + 0.38
                    && (tl[0] - lvbot[0]).abs() <= 0.28
                    && (tl[1] - lvbot[1]).abs() <= 0.16)
                {
                    continue;
                }
                let rest_after_stem: Vec<usize> = core_ids
                    .iter()
                    .copied()
                    .filter(|&i| i != ti && i != lv)
                    .collect();
                let mut td_choices: Vec<Option<usize>> = vec![None];
                for &cand in &rest_after_stem {
                    let tb = nbox(cand);
                    let tw = tb.2 - tb.0;
                    let th = tb.3 - tb.1;
                    let tcx = 0.5 * (tb.0 + tb.2);
                    if is_finite_box(tb)
                        && nends(cand).is_some()
                        && tw <= 0.28
                        && th <= 0.25
                        && tb.1 <= 0.08
                        && tb.3 <= 0.30
                        && (0.20..=0.80).contains(&tcx)
                        && lvb.1 >= tb.3 - 0.12
                    {
                        td_choices.push(Some(cand));
                    }
                }
                for td_opt in td_choices {
                    let td_bot = td_opt.map(|tdi| nbox(tdi).3);
                    let rem_box: Vec<usize> = rest_after_stem
                        .iter()
                        .copied()
                        .filter(|&i| Some(i) != td_opt)
                        .collect();
                    let mut box_cands: Vec<(Vec<usize>, f64, f64, f64, bool)> = Vec::new();
                    for &hz in &rem_box {
                        let hb = nbox(hz);
                        let hw = hb.2 - hb.0;
                        let hh = hb.3 - hb.1;
                        let top_pos_ok = match td_bot {
                            Some(tb3) => hb.1 >= tb3 - 0.08 && hb.1 <= tb3 + 0.14,
                            None => hb.1 <= 0.14,
                        };
                        if !(is_finite_box(hb)
                            && top_pos_ok
                            && hw >= 0.36
                            && (0.20..=0.58).contains(&hh)
                            && hb.0 <= lvb.2 + 0.16
                            && hb.2 >= lvb.2 + 0.24
                            && hb.2 <= 1.00
                            && hb.3 <= 0.68
                            && hb.3 <= tib.1 - 0.08)
                        {
                            continue;
                        }
                        if let Some((top_ok, rt_ok, bot_ok)) = scan_walls(hz, hb)
                            && top_ok
                            && rt_ok
                        {
                            box_cands.push((vec![hz], hb.1, hb.2, hb.3, bot_ok));
                        }
                    }
                    for &tbi in &rem_box {
                        let tbb = nbox(tbi);
                        let tbw = tbb.2 - tbb.0;
                        let tbh = tbb.3 - tbb.1;
                        let top_pos_ok = match td_bot {
                            Some(tb3) => tbb.1 >= tb3 - 0.08 && tbb.1 <= tb3 + 0.14,
                            None => tbb.1 <= 0.14,
                        };
                        if !(is_finite_box(tbb)
                            && top_pos_ok
                            && tbh <= 0.16
                            && tbw >= 0.30
                            && tbw >= 1.9 * tbh
                            && tbb.0 <= lvb.2 + 0.16
                            && tbb.2 <= 1.00)
                        {
                            continue;
                        }
                        for &rvi in &rem_box {
                            if rvi == tbi {
                                continue;
                            }
                            let rvb = nbox(rvi);
                            let rvw = rvb.2 - rvb.0;
                            let rvh = rvb.3 - rvb.1;
                            if !(is_finite_box(rvb)
                                && (0.18..=0.62).contains(&rvh)
                                && rvb.3 <= 0.72
                                && rvb.3 <= tib.1 - 0.08
                                && rvb.1 >= tbb.1 - 0.02
                                && tbb.3 <= rvb.1 + 0.10
                                && rvb.2 >= tbb.2 - 0.14
                                && rvb.2 <= 1.00
                                && rvb.0 >= tbb.2 - 0.26)
                            {
                                continue;
                            }
                            if rvw <= 0.24 {
                                box_cands.push((vec![tbi, rvi], tbb.1, rvb.2, rvb.3, false));
                            } else if rvw >= 0.28
                                && rvb.0 >= lvb.0 - 0.05
                                && let Some((top_ok, rt_ok, bot_ok)) = scan_walls(rvi, rvb)
                                && !top_ok
                                && rt_ok
                                && bot_ok
                            {
                                box_cands.push((vec![tbi, rvi], tbb.1, rvb.2, rvb.3, true));
                            }
                        }
                    }
                    for (box_seq, box_top, box_right, box_bot, has_bot_in_box) in box_cands {
                        let rem2: Vec<usize> = rem_box
                            .iter()
                            .copied()
                            .filter(|i| !box_seq.contains(i))
                            .collect();
                        let check_ihs = |mut ihs: Vec<usize>| -> Option<Vec<usize>> {
                            if !(1..=2).contains(&ihs.len()) {
                                return None;
                            }
                            for &hi in &ihs {
                                let hb = nbox(hi);
                                let hw = hb.2 - hb.0;
                                let hh = hb.3 - hb.1;
                                let (h0, h1p) = nends(hi)?;
                                let hdx = (h1p[0] - h0[0]).abs();
                                let hdy = (h1p[1] - h0[1]).abs();
                                if !(is_finite_box(hb)
                                    && hh <= 0.14
                                    && hw >= 0.24
                                    && hw >= 2.0 * hh
                                    && hdx >= 0.22
                                    && hdy <= 0.30 * hdx
                                    && hb.0 >= lvb.0 - 0.08
                                    && hb.0 <= lvb.2 + 0.18
                                    && hb.2 >= box_right - 0.22
                                    && hb.2 <= box_right + 0.12
                                    && hb.1 >= box_top + 0.04
                                    && hb.3 <= box_bot + 0.14)
                                {
                                    return None;
                                }
                            }
                            ihs.sort_by(|&a, &b| {
                                let ba = nbox(a);
                                let bb = nbox(b);
                                (0.5 * (ba.1 + ba.3)).total_cmp(&(0.5 * (bb.1 + bb.3)))
                            });
                            if ihs.len() == 2 {
                                let b1 = nbox(ihs[0]);
                                let b2 = nbox(ihs[1]);
                                let cy1 = 0.5 * (b1.1 + b1.3);
                                let cy2 = 0.5 * (b2.1 + b2.3);
                                if !(cy2 >= cy1 + 0.10
                                    && cy1 <= box_top + 0.34
                                    && cy2 >= box_bot - 0.18)
                                {
                                    return None;
                                }
                            } else {
                                let b1 = nbox(ihs[0]);
                                let cy1 = 0.5 * (b1.1 + b1.3);
                                if !(has_bot_in_box
                                    && cy1 >= box_top + 0.08
                                    && cy1 <= box_bot - 0.06)
                                {
                                    return None;
                                }
                            }
                            Some(ihs)
                        };
                        if (3..=4).contains(&rem2.len()) && box_right <= 0.94 {
                            for &pi in &rem2 {
                                let pb = nbox(pi);
                                let Some((p0, p1)) = nends(pi) else {
                                    continue;
                                };
                                let (pt, pbot) = if p0[1] <= p1[1] { (p0, p1) } else { (p1, p0) };
                                if !(is_finite_box(pb)
                                    && pt[0] >= pbot[0] + 0.10
                                    && pt[1] <= 0.76
                                    && pbot[1] >= pt[1] + 0.08
                                    && pbot[1] <= 0.90
                                    && pb.0 >= lvb.2 - 0.05
                                    && pb.2 >= 0.62
                                    && pb.1 >= box_bot - 0.16)
                                {
                                    continue;
                                }
                                for &ni in &rem2 {
                                    if ni == pi {
                                        continue;
                                    }
                                    let nb = nbox(ni);
                                    let Some((n0, n1)) = nends(ni) else {
                                        continue;
                                    };
                                    let (nt, nbot) =
                                        if n0[1] <= n1[1] { (n0, n1) } else { (n1, n0) };
                                    if !(is_finite_box(nb)
                                        && nbot[0] >= nt[0] + 0.25
                                        && nbot[1] >= nt[1] + 0.16
                                        && nb.2 >= 0.85
                                        && nb.2 >= box_right + 0.05
                                        && nb.3 >= 0.80
                                        && nb.1 >= box_bot - 0.18
                                        && nb.0 >= lvb.0 + 0.06)
                                    {
                                        continue;
                                    }
                                    let ih_raw: Vec<usize> = rem2
                                        .iter()
                                        .copied()
                                        .filter(|&i| i != pi && i != ni)
                                        .collect();
                                    if let Some(ihs) = check_ihs(ih_raw) {
                                        let mut seq = Vec::with_capacity(core_ids.len());
                                        if let Some(tdi) = td_opt {
                                            seq.push(tdi);
                                        }
                                        seq.extend(box_seq.iter().copied());
                                        seq.extend(ihs);
                                        seq.push(lv);
                                        seq.push(ti);
                                        seq.push(pi);
                                        seq.push(ni);
                                        matches.push(seq);
                                    }
                                }
                            }
                        }
                        if (2..=3).contains(&rem2.len()) {
                            for &di in &rem2 {
                                let db = nbox(di);
                                let dw = db.2 - db.0;
                                let dh = db.3 - db.1;
                                let Some((d0, d1)) = nends(di) else {
                                    continue;
                                };
                                let (dt, dbot) = if d0[1] <= d1[1] { (d0, d1) } else { (d1, d0) };
                                if !(is_finite_box(db)
                                    && dw <= 0.48
                                    && dh <= 0.32
                                    && db.2 >= 0.72
                                    && db.3 >= 0.65
                                    && db.1 >= box_bot - 0.12
                                    && db.0 >= lvb.2 - 0.02
                                    && dbot[0] >= dt[0] + 0.06
                                    && dbot[1] >= dt[1] + 0.08)
                                {
                                    continue;
                                }
                                let ih_raw: Vec<usize> =
                                    rem2.iter().copied().filter(|&i| i != di).collect();
                                if let Some(ihs) = check_ihs(ih_raw) {
                                    let mut seq = Vec::with_capacity(core_ids.len());
                                    if let Some(tdi) = td_opt {
                                        seq.push(tdi);
                                    }
                                    seq.extend(box_seq.iter().copied());
                                    seq.extend(ihs);
                                    seq.push(lv);
                                    seq.push(ti);
                                    seq.push(di);
                                    matches.push(seq);
                                }
                            }
                        }
                    }
                }
            }
        }
        if matches.len() != 1 {
            return false;
        }
        let mut seq = matches.pop().unwrap();
        for &st_id in &stub_ids {
            let sb = &cell[st_id];
            let (sx, sy) = (0.5 * (sb.left + sb.right), 0.5 * (sb.top + sb.bottom));
            let best_pos = seq
                .iter()
                .enumerate()
                .min_by(|(_, a), (_, b)| {
                    let dist2 = |ci: usize| {
                        let cb = &cell[ci];
                        let px = sx.clamp(cb.left, cb.right);
                        let py = sy.clamp(cb.top, cb.bottom);
                        (sx - px).powi(2) + (sy - py).powi(2)
                    };
                    dist2(**a).total_cmp(&dist2(**b))
                })
                .map(|(pos, _)| pos)
                .unwrap_or(seq.len() - 1);
            seq.insert(best_pos + 1, st_id);
        }
        allow_any_order || seq.iter().copied().eq(0..cell.len())
    };

    let idx_of = |c: char| targets.iter().position(|&x| x == c).unwrap();
    let negs: Vec<char> =
        "目日白百口回因国四西田由申甲月朋服肚用同周肉丹册贝见页耳取聪非匪门问闭止正此是定足车舟石立矢牛生皿血甘王己已巳民叉又反皮"
            .chars()
            .collect();
    assert_eq!(negs.len(), 60);

    type GenLiangCfg<'a> = (&'a str, f32, bool, &'a [(char, usize, usize, bool)]);
    let configs: &[GenLiangCfg<'_>] = &[
        (
            "64_def",
            64.0,
            false,
            &[
                ('艮', 0, 6, false),
                ('很', 3, 9, false),
                ('眼', 5, 12, false),
                ('银', 6, 13, false),
                ('艰', 3, 9, false),
                ('痕', 5, 11, false),
                ('哏', 3, 10, false),
                ('良', 0, 8, true),
                ('郎', 0, 7, false),
                ('娘', 4, 11, false),
                ('酿', 7, 15, true),
            ],
        ),
        (
            "80_def",
            80.0,
            false,
            &[
                ('很', 3, 10, false),
                ('根', 4, 11, false),
                ('跟', 7, 14, true),
                ('眼', 5, 12, false),
                ('银', 6, 13, false),
                ('艰', 4, 11, false),
                ('褪', 6, 13, false),
                ('垠', 3, 10, false),
                ('痕', 6, 13, false),
                ('哏', 3, 10, false),
                ('良', 0, 8, false),
                ('浪', 3, 11, false),
                ('娘', 3, 11, false),
                ('琅', 4, 12, true),
                ('踉', 7, 15, true),
                ('稂', 5, 13, false),
            ],
        ),
        (
            "64_m14",
            64.0,
            true,
            &[
                ('艮', 0, 7, false),
                ('很', 3, 10, true),
                ('恨', 2, 9, false),
                ('根', 4, 11, true),
                ('跟', 8, 15, false),
                ('眼', 4, 11, true),
                ('限', 3, 9, false),
                ('龈', 8, 15, false),
                ('哏', 3, 11, true),
                ('浪', 3, 11, false),
                ('琅', 4, 12, false),
            ],
        ),
        (
            "80_m14",
            80.0,
            true,
            &[
                ('艮', 0, 7, false),
                ('很', 3, 10, false),
                ('根', 4, 12, false),
                ('银', 6, 13, false),
                ('艰', 3, 11, false),
                ('恳', 0, 7, false),
                ('垠', 3, 10, false),
                ('痕', 5, 11, false),
                ('哏', 3, 10, false),
                ('浪', 3, 11, false),
                ('粮', 6, 14, false),
                ('娘', 5, 12, false),
                ('酿', 7, 15, false),
                ('琅', 4, 12, false),
                ('榔', 4, 11, false),
                ('踉', 8, 17, false),
                ('稂', 5, 14, false),
                ('即', 0, 6, false),
            ],
        ),
    ];

    for &(label, font_size, margin_14mm, positives) in configs {
        let pages = run_pages(text.clone(), font_size, 7, margin_14mm);
        for &(ch, start, end, allow_stub) in positives {
            let st = &pages[idx_of(ch)];
            assert!(
                check_gen_liang_subcell(&st[start..end], false, allow_stub),
                "{ch} ({label}) slice {start}..{end} failed Rule 0a-29 order check"
            );
        }
        for &neg in &negs {
            let st = &pages[idx_of(neg)];
            if (5..=10).contains(&st.len()) {
                assert!(
                    !check_gen_liang_subcell(st, true, true),
                    "{neg} ({label}) full glyph matched Rule 0a-29"
                );
            }
            for win_len in 5..=10 {
                if win_len > st.len() {
                    continue;
                }
                for start in 0..=(st.len() - win_len) {
                    let end = start + win_len;
                    if !separable(st, start, end) {
                        continue;
                    }
                    assert!(
                        !check_gen_liang_subcell(&st[start..end], true, true),
                        "{neg} ({label}) separable window {start}..{end} matched Rule 0a-29"
                    );
                }
            }
        }
    }
}

#[test]
fn rule_0a30_mu_compounds_real_font_order() {
    use handwriting_core::writerstudio::{Compensation, Mode, Options, generate};
    use handwriting_core::{FontBook, LayoutStyle, Limits, Parameters, RenderRequest};
    use serde_json::Value;
    use std::path::Path;

    let font_path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/font_assets/霞鹜文楷.ttf");
    let font_bytes = std::fs::read(&font_path).expect("bundled LXGW WenKai font");
    let fonts = FontBook::new(&font_bytes, &[]).expect("load FontBook");

    let targets: Vec<char> = concat!(
        "木林森树校机格板材根样标柱桥检杨柳松柏桃梅村权极构架桌案杏李查相想休体桂横梯橙梦",
        "不大太犬天夫央夹手毛水永求救小少还环坏十千午牛生干土王玉丰才寸下示余米来朱矢失未末本束东火父交文赤亦头斗申由甲田口日目白"
    )
    .chars()
    .collect();
    assert_eq!(targets.len(), 100);
    let text = targets
        .iter()
        .map(char::to_string)
        .collect::<Vec<_>>()
        .join("\n---\n");

    let run_pages =
        |text: String, font_size: f32, seed: u64, margin_14mm: bool| -> Vec<Vec<Vec<[f64; 2]>>> {
            let params = if margin_14mm {
                let scale = 1036.0f32 / 1000.0;
                Parameters {
                    width: Some(1036),
                    height: Some(420),
                    font_size: font_size * scale,
                    line_spacing: (font_size * 1.9).round() * scale,
                    left_margin: 98.0,
                    right_margin: 98.0,
                    top_margin: 98.0,
                    bottom_margin: 98.0,
                    layout_style: LayoutStyle::Homework,
                    strikethrough_probability: 0.0,
                    seed,
                    preview: false,
                    ..Parameters::default()
                }
            } else {
                Parameters {
                    width: Some(1000),
                    height: Some(405),
                    font_size,
                    line_spacing: (font_size * 1.9).round(),
                    layout_style: LayoutStyle::Homework,
                    strikethrough_probability: 0.0,
                    seed,
                    preview: false,
                    ..Parameters::default()
                }
            };
            let options = Options {
                width_mm: 148.0,
                pen_mm: 0.35,
                compensation: Compensation::Off,
                mode: Mode::Hybrid,
                dot_dab: false,
                page: None,
            };
            let req = RenderRequest {
                text,
                params,
                fonts: fonts.clone(),
                limits: Limits::default(),
                background: None,
                extra_backgrounds: Vec::new(),
            };
            let book = generate(&req, options, &Cancellation::default(), |_| Ok(())).unwrap();
            let mut buf = Vec::new();
            book.write_plotter_json(&mut buf, &Cancellation::default())
                .unwrap();
            let json: Value = serde_json::from_slice(&buf).unwrap();
            json["pages"]
                .as_array()
                .unwrap()
                .iter()
                .map(|pg| {
                    let mut out = Vec::new();
                    for blk in pg["blocks"].as_array().unwrap() {
                        for st in blk["strokes"].as_array().unwrap() {
                            if st["kind"].as_str() == Some("extra") {
                                continue;
                            }
                            let pts: Vec<[f64; 2]> = st["pts"]
                                .as_array()
                                .unwrap()
                                .iter()
                                .map(|p| [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()])
                                .collect();
                            if pts.len() >= 2 {
                                out.push(pts);
                            }
                        }
                    }
                    out
                })
                .collect()
        };

    struct BBox {
        idxs: Vec<usize>,
        left: f64,
        top: f64,
        right: f64,
        bottom: f64,
    }

    let uf_batches = |sub: &[Vec<[f64; 2]>]| -> Vec<BBox> {
        let n = sub.len();
        let mut parent: Vec<usize> = (0..n).collect();
        let find = |parent: &mut [usize], mut x: usize| {
            while parent[x] != x {
                parent[x] = parent[parent[x]];
                x = parent[x];
            }
            x
        };
        for i in 0..n {
            for j in (i + 1)..n {
                let mut touch = false;
                for pa in [sub[i][0], *sub[i].last().unwrap()] {
                    for pb in [sub[j][0], *sub[j].last().unwrap()] {
                        if (pa[0] - pb[0]).powi(2) + (pa[1] - pb[1]).powi(2) <= 0.205_f64.powi(2) {
                            touch = true;
                        }
                    }
                }
                if touch {
                    let ra = find(&mut parent, i);
                    let rb = find(&mut parent, j);
                    if ra != rb {
                        parent[ra.max(rb)] = ra.min(rb);
                    }
                }
            }
        }
        let mut groups: Vec<Vec<usize>> = vec![Vec::new(); n];
        for i in 0..n {
            let r = find(&mut parent, i);
            groups[r].push(i);
        }
        let mut bs: Vec<BBox> = groups
            .into_iter()
            .filter(|g| !g.is_empty())
            .map(|idxs| {
                let mut left = f64::INFINITY;
                let mut top = f64::INFINITY;
                let mut right = f64::NEG_INFINITY;
                let mut bottom = f64::NEG_INFINITY;
                for &si in &idxs {
                    for p in &sub[si] {
                        left = left.min(p[0]);
                        top = top.min(p[1]);
                        right = right.max(p[0]);
                        bottom = bottom.max(p[1]);
                    }
                }
                BBox {
                    idxs,
                    left,
                    top,
                    right,
                    bottom,
                }
            })
            .collect();
        bs.sort_by_key(|b| *b.idxs.iter().min().unwrap());
        bs
    };

    let separable = |all: &[Vec<[f64; 2]>], start: usize, end: usize| -> bool {
        let in_group = |i: usize| i >= start && i < end;
        for i in 0..all.len() {
            if !in_group(i) {
                continue;
            }
            for j in 0..all.len() {
                if in_group(j) {
                    continue;
                }
                for pa in [all[i][0], *all[i].last().unwrap()] {
                    for pb in [all[j][0], *all[j].last().unwrap()] {
                        if (pa[0] - pb[0]).powi(2) + (pa[1] - pb[1]).powi(2) <= 0.205_f64.powi(2) {
                            return false;
                        }
                    }
                }
            }
        }
        true
    };

    // 1:1 mirror of `try_rule_0a30_mu` operating on Y-down plotter JSON coordinates.
    let check_mu_subcell =
        |sub: &[Vec<[f64; 2]>], allow_any_order: bool, allow_stub: bool| -> bool {
            let cell0 = uf_batches(sub);
            if !(3..=7).contains(&cell0.len()) {
                return false;
            }
            let mut cell: Vec<BBox> = Vec::with_capacity(cell0.len());
            for b in cell0 {
                let mut split = false;
                if b.idxs.len() == 2 {
                    let s0 = &sub[b.idxs[0]];
                    let s1 = &sub[b.idxs[1]];
                    if s0.len() >= 2 && s1.len() >= 2 {
                        let ends = |pts: &[[f64; 2]]| -> ([f64; 2], [f64; 2]) {
                            let a = pts[0];
                            let z = *pts.last().unwrap();
                            if a[1] <= z[1] { (a, z) } else { (z, a) }
                        };
                        let (t0, b0) = ends(s0);
                        let (t1, b1) = ends(s1);
                        let finite = t0[0].is_finite()
                            && t0[1].is_finite()
                            && b0[0].is_finite()
                            && b0[1].is_finite()
                            && t1[0].is_finite()
                            && t1[1].is_finite()
                            && b1[0].is_finite()
                            && b1[1].is_finite();
                        let is_pd = |tp: [f64; 2], bp: [f64; 2], td: [f64; 2], bd: [f64; 2]| {
                            tp[0] - bp[0] >= 0.35
                                && bp[1] - tp[1] >= 0.45
                                && bd[0] - td[0] >= 0.25
                                && bd[1] - td[1] >= 0.15
                        };
                        if finite
                            && (t0[0] - t1[0]).hypot(t0[1] - t1[1]) <= 0.22
                            && (b0[0] - b1[0]).abs() >= 0.80
                            && (is_pd(t0, b0, t1, b1) || is_pd(t1, b1, t0, b0))
                        {
                            for si in b.idxs.iter().copied() {
                                let mut left = f64::INFINITY;
                                let mut top = f64::INFINITY;
                                let mut right = f64::NEG_INFINITY;
                                let mut bottom = f64::NEG_INFINITY;
                                for &p in &sub[si] {
                                    left = left.min(p[0]);
                                    top = top.min(p[1]);
                                    right = right.max(p[0]);
                                    bottom = bottom.max(p[1]);
                                }
                                cell.push(BBox {
                                    idxs: vec![si],
                                    left,
                                    top,
                                    right,
                                    bottom,
                                });
                            }
                            split = true;
                        }
                    }
                }
                if !split {
                    cell.push(b);
                }
            }
            if !(4..=5).contains(&cell.len()) {
                return false;
            }
            let mut c_left = f64::INFINITY;
            let mut c_top = f64::INFINITY;
            let mut c_right = f64::NEG_INFINITY;
            let mut c_bottom = f64::NEG_INFINITY;
            for b in &cell {
                c_left = c_left.min(b.left);
                c_top = c_top.min(b.top);
                c_right = c_right.max(b.right);
                c_bottom = c_bottom.max(b.bottom);
            }
            let cw = c_right - c_left;
            let ch = c_bottom - c_top;
            if !(c_left.is_finite()
                && c_top.is_finite()
                && c_right.is_finite()
                && c_bottom.is_finite()
                && cw.is_finite()
                && ch.is_finite()
                && cw >= 1.50
                && ch >= 1.50
                && ch >= 0.42 * cw
                && ch <= 3.20 * cw)
            {
                return false;
            }
            let mut stub_ids = Vec::new();
            let mut core_ids = Vec::new();
            for (i, b) in cell.iter().enumerate() {
                if (b.right - b.left) <= 0.12 * cw && (b.bottom - b.top) <= 0.06 * ch {
                    stub_ids.push(i);
                } else {
                    core_ids.push(i);
                }
            }
            if !allow_stub && !stub_ids.is_empty() {
                return false;
            }
            let stub_ok = stub_ids.len() <= 1
                && core_ids.len() == 4
                && stub_ids.iter().all(|&st| {
                    let sb = &cell[st];
                    core_ids.iter().any(|&ci| {
                        let cb = &cell[ci];
                        sb.left <= cb.right + 0.10 * cw
                            && sb.right >= cb.left - 0.10 * cw
                            && sb.top <= cb.bottom + 0.09 * ch
                            && sb.bottom >= cb.top - 0.09 * ch
                    })
                });
            if !stub_ok {
                return false;
            }

            let nbox = |i: usize| -> (f64, f64, f64, f64) {
                let b = &cell[i];
                (
                    (b.left - c_left) / cw,
                    (b.top - c_top) / ch,
                    (b.right - c_left) / cw,
                    (b.bottom - c_top) / ch,
                )
            };
            let is_finite_box = |b: (f64, f64, f64, f64)| {
                b.0.is_finite() && b.1.is_finite() && b.2.is_finite() && b.3.is_finite()
            };
            let nends = |i: usize| -> Option<([f64; 2], [f64; 2])> {
                let first_si = *cell[i].idxs.first()?;
                let last_si = *cell[i].idxs.last()?;
                let p0 = *sub[first_si].first()?;
                let p1 = *sub[last_si].last()?;
                let n0 = [(p0[0] - c_left) / cw, (p0[1] - c_top) / ch];
                let n1 = [(p1[0] - c_left) / cw, (p1[1] - c_top) / ch];
                if n0[0].is_finite() && n0[1].is_finite() && n1[0].is_finite() && n1[1].is_finite()
                {
                    Some((n0, n1))
                } else {
                    None
                }
            };
            let top_stem_vertical = |i: usize, ut_x: f64, hcy: f64| -> bool {
                let mut saw_upper = false;
                let mut min_ny = f64::INFINITY;
                for &si in &cell[i].idxs {
                    for p in &sub[si] {
                        let nx = (p[0] - c_left) / cw;
                        let ny = (p[1] - c_top) / ch;
                        if !(nx.is_finite() && ny.is_finite()) {
                            return false;
                        }
                        if ny <= hcy - 0.02 {
                            saw_upper = true;
                            min_ny = min_ny.min(ny);
                            if (nx - ut_x).abs() > 0.24 {
                                return false;
                            }
                        }
                    }
                }
                saw_upper && min_ny.is_finite() && min_ny <= 0.09
            };

            let mut matches: Vec<Vec<usize>> = Vec::new();
            for &hi in &core_ids {
                let hb = nbox(hi);
                let hw = hb.2 - hb.0;
                let hh = hb.3 - hb.1;
                let Some((h0, h1)) = nends(hi) else {
                    continue;
                };
                let hdx = (h1[0] - h0[0]).abs();
                let hdy = (h1[1] - h0[1]).abs();
                if !(is_finite_box(hb)
                    && hh <= 0.18
                    && hw >= 0.60
                    && hdx >= 0.52
                    && hdy <= 0.28 * hdx
                    && hb.0 <= 0.26
                    && hb.2 >= 0.68
                    && hb.1 >= 0.15
                    && hb.3 <= 0.48)
                {
                    continue;
                }
                let hcy = 0.5 * (hb.1 + hb.3);

                // Form A: intact `[h, v, pie, na/dot]`.
                for &vi in &core_ids {
                    if vi == hi {
                        continue;
                    }
                    let vb = nbox(vi);
                    let vw = vb.2 - vb.0;
                    let vh = vb.3 - vb.1;
                    let Some((v0, v1)) = nends(vi) else {
                        continue;
                    };
                    let (vt, vbot) = if v0[1] <= v1[1] { (v0, v1) } else { (v1, v0) };
                    let vdy = vbot[1] - vt[1];
                    let vdx = (vbot[0] - vt[0]).abs();
                    let vcx = 0.5 * (vb.0 + vb.2);
                    if !(is_finite_box(vb)
                        && vw <= 0.24
                        && vh >= 0.72
                        && vb.1 <= 0.09
                        && vb.3 >= 0.84
                        && (vb.3 - vbot[1]) <= 0.045
                        && vdy >= 0.68
                        && vdx <= 0.24 * vdy
                        && vb.1 <= hcy - 0.13
                        && (0.30..=0.78).contains(&vcx)
                        && vcx >= hb.0 + 0.22 * hw
                        && vcx <= hb.2 - 0.12 * hw)
                    {
                        continue;
                    }
                    let rem: Vec<usize> = core_ids
                        .iter()
                        .copied()
                        .filter(|&i| i != hi && i != vi)
                        .collect();
                    for &pi in &rem {
                        let Some(&di) = rem.iter().find(|&&i| i != pi) else {
                            continue;
                        };
                        let pb = nbox(pi);
                        let db = nbox(di);
                        let (Some((p0, p1)), Some((d0, d1))) = (nends(pi), nends(di)) else {
                            continue;
                        };
                        let (pt, pbot) = if p0[1] <= p1[1] { (p0, p1) } else { (p1, p0) };
                        let (dt, dbot) = if d0[1] <= d1[1] { (d0, d1) } else { (d1, d0) };
                        if is_finite_box(pb)
                            && is_finite_box(db)
                            && pt[0] >= pbot[0] + 0.16
                            && pbot[1] >= pt[1] + 0.20
                            && pb.0 <= 0.14
                            && pb.2 <= vcx + 0.22
                            && pt[0] >= vcx - 0.22
                            && pt[0] <= vcx + 0.22
                            && pb.1 >= hb.1 - 0.04
                            && pb.1 <= hcy + 0.28
                            && pb.3 >= 0.58
                            && dbot[0] >= dt[0] + 0.10
                            && dbot[1] >= dt[1] + 0.05
                            && db.0 >= vcx - 0.16
                            && db.2 >= 0.66
                            && dt[0] >= vcx - 0.16
                            && dt[0] <= vcx + 0.28
                            && db.1 >= hcy - 0.04
                            && db.1 <= hcy + 0.26
                            && db.3 <= 1.00
                            && pb.0 <= db.0 - 0.18
                            && pb.2 <= db.2 - 0.18
                        {
                            matches.push(vec![hi, vi, pi, di]);
                        }
                    }
                }

                // Form B: skeleton-split `v` `[h, up_v_pie, low_v, na/dot]`.
                for &ui in &core_ids {
                    if ui == hi {
                        continue;
                    }
                    let ub = nbox(ui);
                    let Some((u0, u1)) = nends(ui) else {
                        continue;
                    };
                    let (ut, ubot) = if u0[1] <= u1[1] { (u0, u1) } else { (u1, u0) };
                    if !(is_finite_box(ub)
                        && ub.0 <= 0.14
                        && ub.1 <= 0.09
                        && ub.2 <= ut[0] + 0.18
                        && ub.3 >= 0.60
                        && ub.3 <= 0.88
                        && ut[0] >= ubot[0] + 0.18
                        && ubot[1] >= ut[1] + 0.52
                        && (0.26..=0.80).contains(&ut[0])
                        && ub.1 <= hcy - 0.13
                        && ut[0] >= hb.0 + 0.16 * hw
                        && ut[0] <= hb.2 + 0.04 * hw
                        && top_stem_vertical(ui, ut[0], hcy))
                    {
                        continue;
                    }
                    let rem: Vec<usize> = core_ids
                        .iter()
                        .copied()
                        .filter(|&i| i != hi && i != ui)
                        .collect();
                    for &lvi in &rem {
                        let Some(&di) = rem.iter().find(|&&i| i != lvi) else {
                            continue;
                        };
                        let lvb = nbox(lvi);
                        let lvw = lvb.2 - lvb.0;
                        let db = nbox(di);
                        let (Some((lv0, lv1)), Some((d0, d1))) = (nends(lvi), nends(di)) else {
                            continue;
                        };
                        let (lvt, lvbot) = if lv0[1] <= lv1[1] {
                            (lv0, lv1)
                        } else {
                            (lv1, lv0)
                        };
                        let lv_dy = lvbot[1] - lvt[1];
                        let lv_dx = (lvbot[0] - lvt[0]).abs();
                        let (dt, dbot) = if d0[1] <= d1[1] { (d0, d1) } else { (d1, d0) };
                        if is_finite_box(lvb)
                            && is_finite_box(db)
                            && lvw <= 0.22
                            && lvb.1 >= hcy - 0.06
                            && lvb.1 <= hcy + 0.34
                            && (lvb.3 - lvb.1) >= 0.38
                            && lvb.3 >= 0.90
                            && lvb.3 >= ub.3 + 0.08
                            && lv_dy >= 0.36
                            && lv_dx <= 0.26 * lv_dy
                            && (lvt[0] - ut[0]).abs() <= 0.22
                            && dbot[0] >= dt[0] + 0.10
                            && dbot[1] >= dt[1] + 0.05
                            && db.0 >= ut[0] - 0.16
                            && db.2 >= 0.66
                            && dt[0] >= ut[0] - 0.16
                            && dt[0] <= ut[0] + 0.28
                            && db.1 >= hcy - 0.04
                            && db.1 <= hcy + 0.26
                            && db.3 <= 1.00
                            && ub.0 <= db.0 - 0.18
                        {
                            matches.push(vec![hi, ui, lvi, di]);
                        }
                    }
                }
            }
            if matches.len() != 1 {
                return false;
            }
            let mut seq = matches.pop().unwrap();
            for &st_id in &stub_ids {
                let sb = &cell[st_id];
                let (sx, sy) = (0.5 * (sb.left + sb.right), 0.5 * (sb.top + sb.bottom));
                let best_pos = seq
                    .iter()
                    .enumerate()
                    .min_by(|(_, a), (_, b)| {
                        let dist2 = |ci: usize| {
                            let cb = &cell[ci];
                            let px = sx.clamp(cb.left, cb.right);
                            let py = sy.clamp(cb.top, cb.bottom);
                            (sx - px).powi(2) + (sy - py).powi(2)
                        };
                        dist2(**a).total_cmp(&dist2(**b))
                    })
                    .map(|(pos, _)| pos)
                    .unwrap_or(seq.len() - 1);
                seq.insert(best_pos + 1, st_id);
            }
            allow_any_order || seq.iter().copied().eq(0..cell.len())
        };

    let idx_of = |c: char| targets.iter().position(|&x| x == c).unwrap();
    let negs: Vec<char> =
        "不大太犬天夫央夹手毛水永求救小少还环坏十千午牛生干土王玉丰才寸下示余米来朱矢失未末本束东火父交文赤亦头斗申由甲田口日目白"
            .chars()
            .collect();
    assert_eq!(negs.len(), 60);

    type MuCfg<'a> = (&'a str, f32, bool, &'a [(char, usize, usize, bool)]);
    let configs: &[MuCfg<'_>] = &[
        (
            "64_def",
            64.0,
            false,
            &[
                ('木', 0, 4, false),
                ('林', 0, 4, false),
                ('森', 4, 8, false),
                ('机', 0, 4, false),
                ('板', 0, 4, false),
                ('检', 1, 5, false),
                ('柏', 0, 4, false),
                ('村', 0, 4, false),
                ('极', 0, 4, false),
                ('构', 0, 4, false),
                ('桌', 6, 10, false),
            ],
        ),
        (
            "80_def",
            80.0,
            false,
            &[
                ('木', 0, 4, false),
                ('林', 0, 4, false),
                ('树', 0, 4, false),
                ('机', 0, 4, false),
                ('格', 0, 4, false),
                ('材', 0, 4, false),
                ('样', 0, 4, false),
                ('桥', 2, 6, false),
                ('检', 0, 4, false),
                ('柳', 0, 4, false),
                ('柏', 0, 4, false),
                ('极', 0, 4, false),
                ('构', 0, 4, false),
                ('架', 6, 10, false),
                ('李', 0, 4, false),
                ('相', 0, 4, false),
                ('想', 0, 4, false),
                ('桂', 0, 4, false),
                ('横', 0, 4, false),
                ('橙', 0, 4, false),
            ],
        ),
        (
            "64_m14",
            64.0,
            true,
            &[
                ('林', 0, 4, false),
                ('森', 0, 4, false),
                ('树', 0, 4, false),
                ('机', 0, 4, false),
                ('格', 0, 4, false),
                ('板', 0, 4, false),
                ('柳', 0, 4, false),
                ('松', 0, 4, false),
                ('柏', 0, 4, false),
                ('架', 6, 10, false),
                ('桌', 5, 9, false),
                ('桂', 0, 4, false),
            ],
        ),
        (
            "80_m14",
            80.0,
            true,
            &[
                ('林', 0, 4, false),
                ('树', 0, 4, false),
                ('校', 0, 4, false),
                ('材', 0, 4, false),
                ('根', 0, 4, false),
                ('标', 0, 4, false),
                ('柱', 0, 4, false),
                ('检', 0, 4, false),
                ('松', 0, 4, false),
                ('极', 0, 4, false),
                ('构', 0, 4, false),
                ('杏', 0, 4, false),
                ('休', 2, 6, false),
                ('桂', 0, 4, false),
                ('横', 0, 4, false),
            ],
        ),
    ];

    for &(label, font_size, margin_14mm, positives) in configs {
        let pages = run_pages(text.clone(), font_size, 7, margin_14mm);
        for &(ch, start, end, allow_stub) in positives {
            let st = &pages[idx_of(ch)];
            assert!(
                check_mu_subcell(&st[start..end], false, allow_stub),
                "{ch} ({label}) slice {start}..{end} failed Rule 0a-30 order check"
            );
        }
        if label == "80_def" {
            let pie = &pages[idx_of('树')][2];
            assert!(
                pie.last().unwrap()[0] < pie[0][0] && pie.last().unwrap()[1] > pie[0][1],
                "树 (80_def) stroke 2 (撇) must travel top-right -> bottom-left in Y-down: {pie:?}"
            );
        }
        for &neg in &negs {
            let st = &pages[idx_of(neg)];
            if (4..=5).contains(&st.len()) {
                assert!(
                    !check_mu_subcell(st, true, true),
                    "{neg} ({label}) full glyph matched Rule 0a-30"
                );
            }
            for win_len in 4..=5 {
                if win_len > st.len() {
                    continue;
                }
                for start in 0..=(st.len() - win_len) {
                    let end = start + win_len;
                    if !separable(st, start, end) {
                        continue;
                    }
                    assert!(
                        !check_mu_subcell(&st[start..end], true, true),
                        "{neg} ({label}) separable window {start}..{end} matched Rule 0a-30"
                    );
                }
            }
        }
    }
}

#[test]
fn rule_0a31_he_compounds_real_font_order() {
    use handwriting_core::writerstudio::{Compensation, Mode, Options, generate};
    use handwriting_core::{
        Cancellation, FontBook, LayoutStyle, Limits, Parameters, RenderRequest,
    };
    use serde_json::Value;
    use std::path::Path;

    let font_path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/font_assets/霞鹜文楷.ttf");
    let font_bytes = std::fs::read(&font_path).expect("bundled LXGW WenKai font");
    let fonts = FontBook::new(&font_bytes, &[]).expect("load FontBook");

    let run_pages =
        |text: String, font_size: f32, seed: u64, margin_14mm: bool| -> Vec<Vec<Vec<[f64; 2]>>> {
            let params = if margin_14mm {
                let scale = 1036.0f32 / 1000.0;
                Parameters {
                    width: Some(1036),
                    height: Some(420),
                    font_size: font_size * scale,
                    line_spacing: (font_size * 1.9).round() * scale,
                    left_margin: 98.0,
                    right_margin: 98.0,
                    top_margin: 98.0,
                    bottom_margin: 98.0,
                    layout_style: LayoutStyle::Homework,
                    strikethrough_probability: 0.0,
                    seed,
                    preview: false,
                    ..Parameters::default()
                }
            } else {
                Parameters {
                    width: Some(1000),
                    height: Some(405),
                    font_size,
                    line_spacing: (font_size * 1.9).round(),
                    layout_style: LayoutStyle::Homework,
                    strikethrough_probability: 0.0,
                    seed,
                    preview: false,
                    ..Parameters::default()
                }
            };
            let options = Options {
                width_mm: 148.0,
                pen_mm: 0.35,
                compensation: Compensation::Off,
                mode: Mode::Hybrid,
                dot_dab: false,
                page: None,
            };
            let req = RenderRequest {
                text,
                params,
                fonts: fonts.clone(),
                limits: Limits::default(),
                background: None,
                extra_backgrounds: Vec::new(),
            };
            let book = generate(&req, options, &Cancellation::default(), |_| Ok(())).unwrap();
            let mut buf = Vec::new();
            book.write_plotter_json(&mut buf, &Cancellation::default())
                .unwrap();
            let json: Value = serde_json::from_slice(&buf).unwrap();
            json["pages"]
                .as_array()
                .unwrap()
                .iter()
                .map(|pg| {
                    let mut out = Vec::new();
                    for blk in pg["blocks"].as_array().unwrap() {
                        for st in blk["strokes"].as_array().unwrap() {
                            if st["kind"].as_str() == Some("extra") {
                                continue;
                            }
                            let pts: Vec<[f64; 2]> = st["pts"]
                                .as_array()
                                .unwrap()
                                .iter()
                                .map(|p| [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()])
                                .collect();
                            if pts.len() >= 2 {
                                out.push(pts);
                            }
                        }
                    }
                    out
                })
                .collect()
        };

    // Exact 100-char stream shared with compare_corpus_r2.py (POS=40, NEG=60).
    let targets: Vec<char> =
        "禾和种科秋称积程稳秒移私租稀税稻稿稼稠稍秘秩秆秉利香委季秀秦梨秃秧稚稽穗颖穆秤秸木林森树校机格板材根牛生午失矢朱千升手毛气米来束果东本未末不大太天夫央夹水永求小少干土王玉丰才寸下示火父交文赤亦头斗申由"
            .chars()
            .collect();
    assert_eq!(targets.len(), 100);
    let text = targets
        .iter()
        .map(|c| c.to_string())
        .collect::<Vec<_>>()
        .join("\n---\n");

    struct GroupEntry {
        left: f64,
        top: f64,
        right: f64,
        bottom: f64,
        idxs: Vec<usize>,
    }
    let uf_batches = |sub: &[Vec<[f64; 2]>]| -> Vec<GroupEntry> {
        let n = sub.len();
        let mut parent: Vec<usize> = (0..n).collect();
        let find = |parent: &mut [usize], mut x: usize| -> usize {
            while parent[x] != x {
                parent[x] = parent[parent[x]];
                x = parent[x];
            }
            x
        };
        let tol2 = 0.205f64 * 0.205;
        for (i, si) in sub.iter().enumerate() {
            let ei = [si[0], *si.last().unwrap()];
            for (j, sj) in sub.iter().enumerate().skip(i + 1) {
                let ej = [sj[0], *sj.last().unwrap()];
                if ei.iter().any(|p| {
                    ej.iter()
                        .any(|q| (p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2) <= tol2)
                }) {
                    let ri = find(&mut parent, i);
                    let rj = find(&mut parent, j);
                    if ri != rj {
                        parent[rj] = ri;
                    }
                }
            }
        }
        let mut group_order: Vec<usize> = Vec::new();
        let mut group_members: Vec<Vec<usize>> = Vec::new();
        for i in 0..n {
            let r = find(&mut parent, i);
            if let Some(pos) = group_order.iter().position(|&x| x == r) {
                group_members[pos].push(i);
            } else {
                group_order.push(r);
                group_members.push(vec![i]);
            }
        }
        group_members
            .into_iter()
            .map(|idxs| {
                let mut left = f64::INFINITY;
                let mut top = f64::INFINITY;
                let mut right = f64::NEG_INFINITY;
                let mut bottom = f64::NEG_INFINITY;
                for &idx in &idxs {
                    for &p in &sub[idx] {
                        left = left.min(p[0]);
                        top = top.min(p[1]);
                        right = right.max(p[0]);
                        bottom = bottom.max(p[1]);
                    }
                }
                GroupEntry {
                    left,
                    top,
                    right,
                    bottom,
                    idxs,
                }
            })
            .collect()
    };

    let separable = |all: &[Vec<[f64; 2]>], start: usize, end: usize| -> bool {
        let in_group = |idx: usize| idx >= start && idx < end;
        for i in start..end {
            for j in 0..all.len() {
                if in_group(j) {
                    continue;
                }
                for pa in [all[i][0], *all[i].last().unwrap()] {
                    for pb in [all[j][0], *all[j].last().unwrap()] {
                        if (pa[0] - pb[0]).powi(2) + (pa[1] - pb[1]).powi(2) <= 0.205_f64.powi(2) {
                            return false;
                        }
                    }
                }
            }
        }
        true
    };

    // 1:1 mirror of `try_rule_0a31_he` operating on Y-down plotter JSON coordinates.
    let check_he_subcell = |sub: &[Vec<[f64; 2]>],
                            allow_any_order: bool,
                            allow_stub: bool|
     -> bool {
        let cell0 = uf_batches(sub);
        if !(3..=7).contains(&cell0.len()) {
            return false;
        }
        let mut cell: Vec<GroupEntry> = Vec::with_capacity(cell0.len());
        for b in cell0 {
            let mut split = false;
            if b.idxs.len() == 2 {
                let s0 = &sub[b.idxs[0]];
                let s1 = &sub[b.idxs[1]];
                if s0.len() >= 2 && s1.len() >= 2 {
                    let ends = |pts: &[[f64; 2]]| -> ([f64; 2], [f64; 2]) {
                        let a = pts[0];
                        let z = *pts.last().unwrap();
                        if a[1] <= z[1] { (a, z) } else { (z, a) }
                    };
                    let (t0, b0) = ends(s0);
                    let (t1, b1) = ends(s1);
                    let finite = t0[0].is_finite()
                        && t0[1].is_finite()
                        && b0[0].is_finite()
                        && b0[1].is_finite()
                        && t1[0].is_finite()
                        && t1[1].is_finite()
                        && b1[0].is_finite()
                        && b1[1].is_finite();
                    let is_pd = |tp: [f64; 2], bp: [f64; 2], td: [f64; 2], bd: [f64; 2]| {
                        tp[0] - bp[0] >= 0.35
                            && bp[1] - tp[1] >= 0.45
                            && bd[0] - td[0] >= 0.25
                            && bd[1] - td[1] >= 0.15
                    };
                    if finite
                        && (t0[0] - t1[0]).hypot(t0[1] - t1[1]) <= 0.22
                        && (b0[0] - b1[0]).abs() >= 0.80
                        && (is_pd(t0, b0, t1, b1) || is_pd(t1, b1, t0, b0))
                    {
                        for si in b.idxs.iter().copied() {
                            let mut left = f64::INFINITY;
                            let mut top = f64::INFINITY;
                            let mut right = f64::NEG_INFINITY;
                            let mut bottom = f64::NEG_INFINITY;
                            for &p in &sub[si] {
                                left = left.min(p[0]);
                                top = top.min(p[1]);
                                right = right.max(p[0]);
                                bottom = bottom.max(p[1]);
                            }
                            cell.push(GroupEntry {
                                left,
                                top,
                                right,
                                bottom,
                                idxs: vec![si],
                            });
                        }
                        split = true;
                    }
                }
            }
            if !split {
                cell.push(b);
            }
        }
        if !(5..=7).contains(&cell.len()) {
            return false;
        }
        let mut c_left = f64::INFINITY;
        let mut c_top = f64::INFINITY;
        let mut c_right = f64::NEG_INFINITY;
        let mut c_bottom = f64::NEG_INFINITY;
        for b in &cell {
            c_left = c_left.min(b.left);
            c_top = c_top.min(b.top);
            c_right = c_right.max(b.right);
            c_bottom = c_bottom.max(b.bottom);
        }
        let cw = c_right - c_left;
        let ch = c_bottom - c_top;
        if !(c_left.is_finite()
            && c_top.is_finite()
            && c_right.is_finite()
            && c_bottom.is_finite()
            && cw.is_finite()
            && ch.is_finite()
            && cw >= 1.50
            && ch >= 1.50
            && ch >= 0.45 * cw
            && ch <= 3.20 * cw)
        {
            return false;
        }
        let mut stub_ids = Vec::new();
        let mut core_ids = Vec::new();
        for (i, b) in cell.iter().enumerate() {
            if (b.right - b.left) <= 0.12 * cw && (b.bottom - b.top) <= 0.06 * ch {
                stub_ids.push(i);
            } else {
                core_ids.push(i);
            }
        }
        if !allow_stub && !stub_ids.is_empty() {
            return false;
        }
        let stub_ok = stub_ids.len() <= 1
            && (5..=6).contains(&core_ids.len())
            && stub_ids.iter().all(|&st| {
                let sb = &cell[st];
                core_ids.iter().any(|&ci| {
                    let cb = &cell[ci];
                    sb.left <= cb.right + 0.10 * cw
                        && sb.right >= cb.left - 0.10 * cw
                        && sb.top <= cb.bottom + 0.09 * ch
                        && sb.bottom >= cb.top - 0.09 * ch
                })
            });
        if !stub_ok {
            return false;
        }

        let nbox = |i: usize| -> (f64, f64, f64, f64) {
            let b = &cell[i];
            (
                (b.left - c_left) / cw,
                (b.top - c_top) / ch,
                (b.right - c_left) / cw,
                (b.bottom - c_top) / ch,
            )
        };
        let is_finite_box = |b: (f64, f64, f64, f64)| {
            b.0.is_finite() && b.1.is_finite() && b.2.is_finite() && b.3.is_finite()
        };
        let nends = |i: usize| -> Option<([f64; 2], [f64; 2])> {
            let first_si = *cell[i].idxs.first()?;
            let last_si = *cell[i].idxs.last()?;
            let p0 = *sub[first_si].first()?;
            let p1 = *sub[last_si].last()?;
            let n0 = [(p0[0] - c_left) / cw, (p0[1] - c_top) / ch];
            let n1 = [(p1[0] - c_left) / cw, (p1[1] - c_top) / ch];
            if n0[0].is_finite() && n0[1].is_finite() && n1[0].is_finite() && n1[1].is_finite() {
                Some((n0, n1))
            } else {
                None
            }
        };
        let top_stem_vertical = |i: usize, ut_x: f64, hcy: f64| -> bool {
            let mut saw_upper = false;
            let mut min_ny = f64::INFINITY;
            for &si in &cell[i].idxs {
                for p in &sub[si] {
                    let nx = (p[0] - c_left) / cw;
                    let ny = (p[1] - c_top) / ch;
                    if !(nx.is_finite() && ny.is_finite()) {
                        return false;
                    }
                    if ny <= hcy - 0.02 {
                        saw_upper = true;
                        min_ny = min_ny.min(ny);
                        if (nx - ut_x).abs() > 0.24 {
                            return false;
                        }
                    }
                }
            }
            saw_upper && min_ny.is_finite() && min_ny <= hcy - 0.08
        };
        let valid_tp = |ti: usize| -> Option<(f64, f64, f64, f64)> {
            let tb = nbox(ti);
            let (t0, t1) = nends(ti)?;
            let (tl, tr) = if t0[0] <= t1[0] { (t0, t1) } else { (t1, t0) };
            let tdx = tr[0] - tl[0];
            let tdy = tl[1] - tr[1];
            if is_finite_box(tb)
                && tb.1 <= 0.06
                && tb.3 <= 0.30
                && (tb.3 - tb.1) >= 0.06
                && (tb.3 - tb.1) <= 0.28
                && tdx >= 0.22
                && tdy >= 0.04
                && tdy <= 0.65 * tdx
                && tb.0 <= 0.36
                && tb.2 >= 0.45
                && tb.2 <= 1.00
            {
                Some(tb)
            } else {
                None
            }
        };
        let valid_pie_na = |pi: usize, di: usize, pivot_x: f64, hcy: f64, hb_top: f64| -> bool {
            let pb = nbox(pi);
            let db = nbox(di);
            let (Some((p0, p1)), Some((d0, d1))) = (nends(pi), nends(di)) else {
                return false;
            };
            let (pt, pbot) = if p0[1] <= p1[1] { (p0, p1) } else { (p1, p0) };
            let (dt, dbot) = if d0[1] <= d1[1] { (d0, d1) } else { (d1, d0) };
            is_finite_box(pb)
                && is_finite_box(db)
                && pt[0] >= pbot[0] + 0.16
                && pbot[1] >= pt[1] + 0.20
                && pb.0 <= 0.14
                && pb.2 <= pivot_x + 0.22
                && pt[0] >= pivot_x - 0.22
                && pt[0] <= pivot_x + 0.22
                && pb.1 >= hb_top - 0.04
                && pb.1 >= hcy - 0.04
                && pb.1 <= hcy + 0.30
                && pb.3 >= 0.58
                && dbot[0] >= dt[0] + 0.10
                && dbot[1] >= dt[1] + 0.05
                && db.0 >= pivot_x - 0.16
                && db.2 >= 0.66
                && dt[0] >= pivot_x - 0.16
                && dt[0] <= pivot_x + 0.28
                && db.1 >= hcy - 0.04
                && db.1 <= hcy + 0.28
                && db.3 <= 1.00
                && pb.0 <= db.0 - 0.18
                && pb.2 <= db.2 - 0.18
        };

        let mut matches: Vec<Vec<usize>> = Vec::new();
        if core_ids.len() == 5 {
            for &ti in &core_ids {
                let Some(tb) = valid_tp(ti) else {
                    continue;
                };
                for &hi in &core_ids {
                    if hi == ti {
                        continue;
                    }
                    let hb = nbox(hi);
                    let hw = hb.2 - hb.0;
                    let hh = hb.3 - hb.1;
                    let Some((h0, h1)) = nends(hi) else {
                        continue;
                    };
                    let hdx = (h1[0] - h0[0]).abs();
                    let hdy = (h1[1] - h0[1]).abs();
                    let hcy = 0.5 * (hb.1 + hb.3);
                    if !(is_finite_box(hb)
                        && hh <= 0.18
                        && hw >= 0.58
                        && hdx >= 0.50
                        && hdy <= 0.28 * hdx
                        && hb.0 <= 0.24
                        && hb.2 >= 0.68
                        && hb.1 >= 0.22
                        && hb.3 <= 0.54
                        && hb.1 >= tb.3 - 0.10
                        && tb.3 <= hcy + 0.02
                        && tb.2 >= hb.0 + 0.25 * hw
                        && tb.0 <= hb.2 - 0.15 * hw)
                    {
                        continue;
                    }

                    // Form A: intact `[tp, h, v, pie, na/dot]`.
                    for &vi in &core_ids {
                        if vi == ti || vi == hi {
                            continue;
                        }
                        let vb = nbox(vi);
                        let vw = vb.2 - vb.0;
                        let vh = vb.3 - vb.1;
                        let Some((v0, v1)) = nends(vi) else {
                            continue;
                        };
                        let (vt, vbot) = if v0[1] <= v1[1] { (v0, v1) } else { (v1, v0) };
                        let vdy = vbot[1] - vt[1];
                        let vdx = (vbot[0] - vt[0]).abs();
                        let vcx = 0.5 * (vb.0 + vb.2);
                        if !(is_finite_box(vb)
                            && vw <= 0.28
                            && vh >= 0.64
                            && vb.1 >= 0.04
                            && vb.1 >= tb.1 + 0.04
                            && vb.1 <= tb.3 + 0.08
                            && vb.1 <= hcy - 0.08
                            && vb.3 >= 0.84
                            && (vb.3 - vbot[1]) <= 0.045
                            && vdy >= 0.60
                            && vdx <= 0.32 * vdy
                            && (0.30..=0.78).contains(&vcx)
                            && vcx >= hb.0 + 0.22 * hw
                            && vcx <= hb.2 - 0.12 * hw)
                        {
                            continue;
                        }
                        let rem: Vec<usize> = core_ids
                            .iter()
                            .copied()
                            .filter(|&i| i != ti && i != hi && i != vi)
                            .collect();
                        for &pi in &rem {
                            let Some(&di) = rem.iter().find(|&&i| i != pi) else {
                                continue;
                            };
                            if valid_pie_na(pi, di, vcx, hcy, hb.1) {
                                matches.push(vec![ti, hi, vi, pi, di]);
                            }
                        }
                    }

                    // Form B: split-`v` `[tp, h, up_v_pie, low_v, na/dot]`.
                    for &ui in &core_ids {
                        if ui == ti || ui == hi {
                            continue;
                        }
                        let ub = nbox(ui);
                        let Some((u0, u1)) = nends(ui) else {
                            continue;
                        };
                        let (ut, ubot) = if u0[1] <= u1[1] { (u0, u1) } else { (u1, u0) };
                        if !(is_finite_box(ub)
                            && ub.0 <= 0.14
                            && ub.1 >= 0.04
                            && ub.1 >= tb.1 + 0.04
                            && ub.1 <= tb.3 + 0.08
                            && ub.1 <= hcy - 0.08
                            && ub.2 <= ut[0] + 0.18
                            && ub.3 >= 0.58
                            && ub.3 <= 0.88
                            && ut[0] >= ubot[0] + 0.18
                            && ubot[1] >= ut[1] + 0.46
                            && (0.26..=0.80).contains(&ut[0])
                            && ut[0] >= hb.0 + 0.16 * hw
                            && ut[0] <= hb.2 + 0.04 * hw
                            && top_stem_vertical(ui, ut[0], hcy))
                        {
                            continue;
                        }
                        let rem: Vec<usize> = core_ids
                            .iter()
                            .copied()
                            .filter(|&i| i != ti && i != hi && i != ui)
                            .collect();
                        for &lvi in &rem {
                            let Some(&di) = rem.iter().find(|&&i| i != lvi) else {
                                continue;
                            };
                            let lvb = nbox(lvi);
                            let lvw = lvb.2 - lvb.0;
                            let db = nbox(di);
                            let (Some((lv0, lv1)), Some((d0, d1))) = (nends(lvi), nends(di)) else {
                                continue;
                            };
                            let (lvt, lvbot) = if lv0[1] <= lv1[1] {
                                (lv0, lv1)
                            } else {
                                (lv1, lv0)
                            };
                            let lv_dy = lvbot[1] - lvt[1];
                            let lv_dx = (lvbot[0] - lvt[0]).abs();
                            let (dt, dbot) = if d0[1] <= d1[1] { (d0, d1) } else { (d1, d0) };
                            if is_finite_box(lvb)
                                && is_finite_box(db)
                                && lvw <= 0.26
                                && lvb.1 >= hcy - 0.06
                                && lvb.1 <= hcy + 0.34
                                && (lvb.3 - lvb.1) >= 0.36
                                && lvb.3 >= 0.90
                                && lvb.3 >= ub.3 + 0.08
                                && lv_dy >= 0.32
                                && lv_dx <= 0.32 * lv_dy
                                && (lvt[0] - ut[0]).abs() <= 0.22
                                && dbot[0] >= dt[0] + 0.10
                                && dbot[1] >= dt[1] + 0.05
                                && db.0 >= ut[0] - 0.16
                                && db.2 >= 0.66
                                && dt[0] >= ut[0] - 0.16
                                && dt[0] <= ut[0] + 0.28
                                && db.1 >= hcy - 0.04
                                && db.1 <= hcy + 0.28
                                && db.3 <= 1.00
                                && ub.0 <= db.0 - 0.18
                            {
                                matches.push(vec![ti, hi, ui, lvi, di]);
                            }
                        }
                    }
                }
            }
        } else {
            for &ti in &core_ids {
                let Some(tb) = valid_tp(ti) else {
                    continue;
                };
                // Form C: split-`h` `[tp, hl, hr, v, pie, na/dot]`.
                for &hli in &core_ids {
                    if hli == ti {
                        continue;
                    }
                    let hlb = nbox(hli);
                    let hlw = hlb.2 - hlb.0;
                    let hlh = hlb.3 - hlb.1;
                    let Some((hl0, hl1)) = nends(hli) else {
                        continue;
                    };
                    let hldx = (hl1[0] - hl0[0]).abs();
                    let hldy = (hl1[1] - hl0[1]).abs();
                    let hlcy = 0.5 * (hlb.1 + hlb.3);
                    if !(is_finite_box(hlb)
                        && hlb.0 <= 0.24
                        && hlw >= 0.20
                        && hlh <= 0.16
                        && hldx >= 0.16
                        && hldy <= 0.30 * hldx
                        && hlb.1 >= 0.22
                        && hlb.3 <= 0.54)
                    {
                        continue;
                    }
                    for &hri in &core_ids {
                        if hri == ti || hri == hli {
                            continue;
                        }
                        let hrb = nbox(hri);
                        let hrw = hrb.2 - hrb.0;
                        let hrh = hrb.3 - hrb.1;
                        let Some((hr0, hr1)) = nends(hri) else {
                            continue;
                        };
                        let hrdx = (hr1[0] - hr0[0]).abs();
                        let hrdy = (hr1[1] - hr0[1]).abs();
                        let hrcy = 0.5 * (hrb.1 + hrb.3);
                        let hb_left = hlb.0;
                        let hb_right = hrb.2;
                        let hb_top = hlb.1.min(hrb.1);
                        let hb_bot = hlb.3.max(hrb.3);
                        let hw = hb_right - hb_left;
                        let hcy = 0.5 * (hlcy + hrcy);
                        if !(is_finite_box(hrb)
                            && hrb.2 >= 0.68
                            && hrw >= 0.20
                            && hrh <= 0.16
                            && hrdx >= 0.16
                            && hrdy <= 0.30 * hrdx
                            && hrb.1 >= 0.22
                            && hrb.3 <= 0.54
                            && hlb.0 < hrb.0
                            && hlb.2 <= hrb.0 + 0.08
                            && hw >= 0.60
                            && (hlcy - hrcy).abs() <= 0.12
                            && hb_top >= tb.3 - 0.10
                            && hb_bot <= 0.54
                            && tb.3 <= hcy + 0.02
                            && tb.2 >= hb_left + 0.25 * hw
                            && tb.0 <= hb_right - 0.15 * hw)
                        {
                            continue;
                        }
                        for &vi in &core_ids {
                            if vi == ti || vi == hli || vi == hri {
                                continue;
                            }
                            let vb = nbox(vi);
                            let vw = vb.2 - vb.0;
                            let vh = vb.3 - vb.1;
                            let Some((v0, v1)) = nends(vi) else {
                                continue;
                            };
                            let (vt, vbot) = if v0[1] <= v1[1] { (v0, v1) } else { (v1, v0) };
                            let vdy = vbot[1] - vt[1];
                            let vdx = (vbot[0] - vt[0]).abs();
                            let vcx = 0.5 * (vb.0 + vb.2);
                            if !(is_finite_box(vb)
                                && vw <= 0.28
                                && vh >= 0.64
                                && vb.1 >= 0.04
                                && vb.1 >= tb.1 + 0.04
                                && vb.1 <= tb.3 + 0.08
                                && vb.1 <= hcy - 0.08
                                && vb.3 >= 0.84
                                && (vb.3 - vbot[1]) <= 0.045
                                && vdy >= 0.60
                                && vdx <= 0.32 * vdy
                                && (0.30..=0.78).contains(&vcx)
                                && vcx >= hb_left + 0.22 * hw
                                && vcx <= hb_right - 0.12 * hw
                                && hlb.2 <= vcx + 0.14
                                && hrb.0 >= vcx - 0.14)
                            {
                                continue;
                            }
                            let rem: Vec<usize> = core_ids
                                .iter()
                                .copied()
                                .filter(|&i| i != ti && i != hli && i != hri && i != vi)
                                .collect();
                            for &pi in &rem {
                                let Some(&di) = rem.iter().find(|&&i| i != pi) else {
                                    continue;
                                };
                                if valid_pie_na(pi, di, vcx, hcy, hb_top) {
                                    matches.push(vec![ti, hli, hri, vi, pi, di]);
                                }
                            }
                        }
                    }
                }

                // Form D: 6-core split-`v` `[tp, h, up_v, low_v, pie, na/dot]`.
                for &hi in &core_ids {
                    if hi == ti {
                        continue;
                    }
                    let hb = nbox(hi);
                    let hw = hb.2 - hb.0;
                    let hh = hb.3 - hb.1;
                    let Some((h0, h1)) = nends(hi) else {
                        continue;
                    };
                    let hdx = (h1[0] - h0[0]).abs();
                    let hdy = (h1[1] - h0[1]).abs();
                    let hcy = 0.5 * (hb.1 + hb.3);
                    if !(is_finite_box(hb)
                        && hh <= 0.18
                        && hw >= 0.58
                        && hdx >= 0.50
                        && hdy <= 0.28 * hdx
                        && hb.0 <= 0.24
                        && hb.2 >= 0.68
                        && hb.1 >= 0.22
                        && hb.3 <= 0.54
                        && hb.1 >= tb.3 - 0.10
                        && tb.3 <= hcy + 0.02
                        && tb.2 >= hb.0 + 0.25 * hw
                        && tb.0 <= hb.2 - 0.15 * hw)
                    {
                        continue;
                    }
                    for &uvi in &core_ids {
                        if uvi == ti || uvi == hi {
                            continue;
                        }
                        let uvb = nbox(uvi);
                        let uvw = uvb.2 - uvb.0;
                        let Some((uv0, uv1)) = nends(uvi) else {
                            continue;
                        };
                        let (uvt, uvbot) = if uv0[1] <= uv1[1] {
                            (uv0, uv1)
                        } else {
                            (uv1, uv0)
                        };
                        let uv_dy = uvbot[1] - uvt[1];
                        let uv_dx = (uvbot[0] - uvt[0]).abs();
                        let uvcx = 0.5 * (uvb.0 + uvb.2);
                        if !(is_finite_box(uvb)
                            && uvw <= 0.20
                            && uvb.1 >= 0.04
                            && uvb.1 >= tb.1 + 0.04
                            && uvb.1 <= tb.3 + 0.08
                            && uvb.1 <= hcy - 0.08
                            && uvb.3 >= hb.1 - 0.06
                            && uvb.3 <= hb.3 + 0.08
                            && uv_dy >= 0.10
                            && uv_dx <= 0.35 * uv_dy
                            && (0.30..=0.78).contains(&uvcx)
                            && uvcx >= hb.0 + 0.22 * hw
                            && uvcx <= hb.2 - 0.12 * hw)
                        {
                            continue;
                        }
                        for &lvi in &core_ids {
                            if lvi == ti || lvi == hi || lvi == uvi {
                                continue;
                            }
                            let lvb = nbox(lvi);
                            let lvw = lvb.2 - lvb.0;
                            let Some((lv0, lv1)) = nends(lvi) else {
                                continue;
                            };
                            let (lvt, lvbot) = if lv0[1] <= lv1[1] {
                                (lv0, lv1)
                            } else {
                                (lv1, lv0)
                            };
                            let lv_dy = lvbot[1] - lvt[1];
                            let lv_dx = (lvbot[0] - lvt[0]).abs();
                            let lvcx = 0.5 * (lvb.0 + lvb.2);
                            if !(is_finite_box(lvb)
                                && lvw <= 0.24
                                && lvb.1 >= hb.1 - 0.04
                                && lvb.1 <= hcy + 0.20
                                && lvb.1 >= uvb.3 - 0.06
                                && lvb.3 >= 0.86
                                && (lvb.3 - lvbot[1]) <= 0.045
                                && lv_dy >= 0.44
                                && lv_dx <= 0.28 * lv_dy
                                && (lvcx - uvcx).abs() <= 0.12)
                            {
                                continue;
                            }
                            let rem: Vec<usize> = core_ids
                                .iter()
                                .copied()
                                .filter(|&i| i != ti && i != hi && i != uvi && i != lvi)
                                .collect();
                            for &pi in &rem {
                                let Some(&di) = rem.iter().find(|&&i| i != pi) else {
                                    continue;
                                };
                                if valid_pie_na(pi, di, 0.5 * (uvcx + lvcx), hcy, hb.1) {
                                    matches.push(vec![ti, hi, uvi, lvi, pi, di]);
                                }
                            }
                        }
                    }
                }
            }
        }
        if matches.len() != 1 {
            return false;
        }
        let mut seq = matches.pop().unwrap();
        for &st_id in &stub_ids {
            let sb = &cell[st_id];
            let (sx, sy) = (0.5 * (sb.left + sb.right), 0.5 * (sb.top + sb.bottom));
            let best_pos = seq
                .iter()
                .enumerate()
                .min_by(|(_, a), (_, b)| {
                    let dist2 = |ci: usize| {
                        let cb = &cell[ci];
                        let px = sx.clamp(cb.left, cb.right);
                        let py = sy.clamp(cb.top, cb.bottom);
                        (sx - px).powi(2) + (sy - py).powi(2)
                    };
                    dist2(**a).total_cmp(&dist2(**b))
                })
                .map(|(pos, _)| pos)
                .unwrap_or(seq.len() - 1);
            seq.insert(best_pos + 1, st_id);
        }
        allow_any_order || seq.iter().copied().eq(0..cell.len())
    };

    let idx_of = |c: char| targets.iter().position(|&x| x == c).unwrap();
    let negs: Vec<char> =
        "木林森树校机格板材根牛生午失矢朱千升手毛气米来束果东本未末不大太天夫央夹水永求小少干土王玉丰才寸下示火父交文赤亦头斗申由"
            .chars()
            .collect();
    assert_eq!(negs.len(), 60);

    type HeCfg<'a> = (&'a str, f32, bool, &'a [(char, usize, usize, bool)]);
    let configs: &[HeCfg<'_>] = &[
        (
            "64_def",
            64.0,
            false,
            &[
                ('禾', 0, 5, false),
                ('科', 0, 5, false),
                ('秋', 0, 5, false),
                ('程', 0, 5, false),
                ('秒', 0, 5, false),
                ('税', 0, 5, false),
                ('稍', 0, 6, true),
                ('利', 0, 5, false),
                ('秀', 0, 5, false),
                ('稚', 0, 5, false),
                ('颖', 2, 7, false),
                ('穆', 0, 5, false),
            ],
        ),
        (
            "80_def",
            80.0,
            false,
            &[
                ('禾', 0, 5, false),
                ('科', 0, 6, false),
                ('称', 0, 6, false),
                ('积', 0, 5, false),
                ('程', 0, 5, false),
                ('私', 0, 5, false),
                ('租', 0, 5, false),
                ('稀', 0, 5, false),
                ('税', 0, 5, false),
                ('稼', 0, 5, false),
                ('稍', 0, 5, false),
                ('秀', 0, 5, false),
                ('秧', 0, 5, false),
                ('稽', 0, 5, false),
                ('颖', 2, 7, false),
            ],
        ),
        (
            "64_m14",
            64.0,
            true,
            &[
                ('禾', 0, 5, false),
                ('称', 0, 5, false),
                ('积', 0, 5, false),
                ('秒', 0, 5, false),
                ('移', 0, 6, true),
                ('私', 0, 5, false),
                ('稻', 0, 5, false),
                ('秩', 0, 5, false),
                ('利', 0, 5, false),
                ('香', 0, 5, false),
                ('秀', 0, 5, false),
                ('秧', 0, 5, false),
            ],
        ),
        (
            "80_m14",
            80.0,
            true,
            &[
                ('禾', 0, 5, false),
                ('称', 0, 5, false),
                ('私', 0, 5, false),
                ('租', 0, 5, false),
                ('税', 0, 5, false),
                ('稠', 0, 6, true),
                ('稍', 0, 6, false),
                ('秘', 0, 5, false),
                ('秆', 0, 5, false),
                ('香', 0, 6, true),
                ('稚', 0, 5, false),
                ('稽', 0, 5, false),
            ],
        ),
    ];

    for &(label, font_size, margin_14mm, positives) in configs {
        let pages = run_pages(text.clone(), font_size, 7, margin_14mm);
        for &(ch, start, end, allow_stub) in positives {
            let st = &pages[idx_of(ch)];
            assert!(
                check_he_subcell(&st[start..end], false, allow_stub),
                "{ch} ({label}) slice {start}..{end} failed Rule 0a-31 order check"
            );
        }
        if label == "64_def" {
            let pie = &pages[idx_of('秒')][3];
            assert!(
                pie.last().unwrap()[0] < pie[0][0] && pie.last().unwrap()[1] > pie[0][1],
                "秒 (64_def) stroke 3 (撇) must travel top-right -> bottom-left in Y-down: {pie:?}"
            );
        }
        if label == "80_def" {
            let pie = &pages[idx_of('科')][4];
            assert!(
                pie.last().unwrap()[0] < pie[0][0] && pie.last().unwrap()[1] > pie[0][1],
                "科 (80_def) stroke 4 (撇) must travel top-right -> bottom-left in Y-down: {pie:?}"
            );
        }
        for &neg in &negs {
            let st = &pages[idx_of(neg)];
            if (5..=7).contains(&st.len()) {
                assert!(
                    !check_he_subcell(st, true, true),
                    "{neg} ({label}) full glyph matched Rule 0a-31"
                );
            }
            for win_len in 5..=7 {
                if win_len > st.len() {
                    continue;
                }
                for start in 0..=(st.len() - win_len) {
                    let end = start + win_len;
                    if !separable(st, start, end) {
                        continue;
                    }
                    assert!(
                        !check_he_subcell(&st[start..end], true, true),
                        "{neg} ({label}) separable window {start}..{end} matched Rule 0a-31"
                    );
                }
            }
        }
    }
}

#[test]
fn rule_0a32_mi_compounds_real_font_order() {
    use handwriting_core::writerstudio::{Compensation, Mode, Options, generate};
    use handwriting_core::{
        Cancellation, FontBook, LayoutStyle, Limits, Parameters, RenderRequest,
    };
    use serde_json::Value;
    use std::path::Path;

    let font_path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/font_assets/霞鹜文楷.ttf");
    let font_bytes = std::fs::read(&font_path).expect("bundled LXGW WenKai font");
    let fonts = FontBook::new(&font_bytes, &[]).expect("load FontBook");

    let run_pages =
        |text: String, font_size: f32, seed: u64, margin_14mm: bool| -> Vec<Vec<Vec<[f64; 2]>>> {
            let params = if margin_14mm {
                let scale = 1036.0f32 / 1000.0;
                Parameters {
                    width: Some(1036),
                    height: Some(420),
                    font_size: font_size * scale,
                    line_spacing: (font_size * 1.9).round() * scale,
                    left_margin: 98.0,
                    right_margin: 98.0,
                    top_margin: 98.0,
                    bottom_margin: 98.0,
                    layout_style: LayoutStyle::Homework,
                    strikethrough_probability: 0.0,
                    seed,
                    preview: false,
                    ..Parameters::default()
                }
            } else {
                Parameters {
                    width: Some(1000),
                    height: Some(405),
                    font_size,
                    line_spacing: (font_size * 1.9).round(),
                    layout_style: LayoutStyle::Homework,
                    strikethrough_probability: 0.0,
                    seed,
                    preview: false,
                    ..Parameters::default()
                }
            };
            let options = Options {
                width_mm: 148.0,
                pen_mm: 0.35,
                compensation: Compensation::Off,
                mode: Mode::Hybrid,
                dot_dab: false,
                page: None,
            };
            let req = RenderRequest {
                text,
                params,
                fonts: fonts.clone(),
                limits: Limits::default(),
                background: None,
                extra_backgrounds: Vec::new(),
            };
            let book = generate(&req, options, &Cancellation::default(), |_| Ok(())).unwrap();
            let mut buf = Vec::new();
            book.write_plotter_json(&mut buf, &Cancellation::default())
                .unwrap();
            let json: Value = serde_json::from_slice(&buf).unwrap();
            json["pages"]
                .as_array()
                .unwrap()
                .iter()
                .map(|pg| {
                    let mut out = Vec::new();
                    for blk in pg["blocks"].as_array().unwrap() {
                        for st in blk["strokes"].as_array().unwrap() {
                            if st["kind"].as_str() == Some("extra") {
                                continue;
                            }
                            let pts: Vec<[f64; 2]> = st["pts"]
                                .as_array()
                                .unwrap()
                                .iter()
                                .map(|p| [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()])
                                .collect();
                            if pts.len() >= 2 {
                                out.push(pts);
                            }
                        }
                    }
                    out
                })
                .collect()
        };

    // Exact 100-char stream shared with compare_corpus_r4.py (POS=40, NEG=60).
    let targets: Vec<char> =
        "米粉精糖粮粗粒料类籽粘糊糕糟粪粥粹粼粽糙糜糠糨糯粱粟粤迷谜眯麟嶙遴菊掬麴气奥断继木林森树校机格板材根禾和种科秋称积程稳秒来束果东本未末朱矢失牛生午千升手毛不大太犬天夫央夹水永求救小少火炎灯烧炒平半羊兰"
            .chars()
            .collect();
    assert_eq!(targets.len(), 100);
    let text = targets
        .iter()
        .map(char::to_string)
        .collect::<Vec<_>>()
        .join("\n---\n");

    struct GroupEntry {
        left: f64,
        top: f64,
        right: f64,
        bottom: f64,
        idxs: Vec<usize>,
    }

    let uf_batches = |sub: &[Vec<[f64; 2]>]| -> Vec<GroupEntry> {
        let n = sub.len();
        let mut parent: Vec<usize> = (0..n).collect();
        let find = |p: &mut [usize], mut x: usize| -> usize {
            while p[x] != x {
                p[x] = p[p[x]];
                x = p[x];
            }
            x
        };
        let tol2 = 0.205_f64.powi(2);
        for (i, si) in sub.iter().enumerate() {
            let ei = [si[0], *si.last().unwrap()];
            for (j, sj) in sub.iter().enumerate().skip(i + 1) {
                let ej = [sj[0], *sj.last().unwrap()];
                if ei.iter().any(|p| {
                    ej.iter()
                        .any(|q| (p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2) <= tol2)
                }) {
                    let ri = find(&mut parent, i);
                    let rj = find(&mut parent, j);
                    if ri != rj {
                        parent[rj] = ri;
                    }
                }
            }
        }
        let mut group_order: Vec<usize> = Vec::new();
        let mut group_members: Vec<Vec<usize>> = Vec::new();
        for i in 0..n {
            let r = find(&mut parent, i);
            if let Some(pos) = group_order.iter().position(|&x| x == r) {
                group_members[pos].push(i);
            } else {
                group_order.push(r);
                group_members.push(vec![i]);
            }
        }
        group_members
            .into_iter()
            .map(|idxs| {
                let mut left = f64::INFINITY;
                let mut top = f64::INFINITY;
                let mut right = f64::NEG_INFINITY;
                let mut bottom = f64::NEG_INFINITY;
                for &idx in &idxs {
                    for &p in &sub[idx] {
                        left = left.min(p[0]);
                        top = top.min(p[1]);
                        right = right.max(p[0]);
                        bottom = bottom.max(p[1]);
                    }
                }
                GroupEntry {
                    left,
                    top,
                    right,
                    bottom,
                    idxs,
                }
            })
            .collect()
    };

    let separable = |all: &[Vec<[f64; 2]>], start: usize, end: usize| -> bool {
        let in_group = |idx: usize| idx >= start && idx < end;
        for i in start..end {
            for j in 0..all.len() {
                if in_group(j) {
                    continue;
                }
                for pa in [all[i][0], *all[i].last().unwrap()] {
                    for pb in [all[j][0], *all[j].last().unwrap()] {
                        if (pa[0] - pb[0]).powi(2) + (pa[1] - pb[1]).powi(2) <= 0.205_f64.powi(2) {
                            return false;
                        }
                    }
                }
            }
        }
        true
    };

    // 1:1 mirror of `expand_apex_fused_wings` + `try_rule_0a32_mi` on Y-down plotter JSON.
    let check_mi_subcell = |sub: &[Vec<[f64; 2]>],
                            allow_any_order: bool,
                            allow_stub: bool|
     -> bool {
        let cell0 = uf_batches(sub);
        if !(3..=8).contains(&cell0.len()) {
            return false;
        }
        let mut cell: Vec<GroupEntry> = Vec::with_capacity(cell0.len());
        for b in cell0 {
            let mut split = false;
            if b.idxs.len() == 2 {
                let s0 = &sub[b.idxs[0]];
                let s1 = &sub[b.idxs[1]];
                if s0.len() >= 2 && s1.len() >= 2 {
                    let ends = |pts: &[[f64; 2]]| -> ([f64; 2], [f64; 2]) {
                        let a = pts[0];
                        let z = *pts.last().unwrap();
                        if a[1] <= z[1] { (a, z) } else { (z, a) }
                    };
                    let (t0, b0) = ends(s0);
                    let (t1, b1) = ends(s1);
                    let finite = t0[0].is_finite()
                        && t0[1].is_finite()
                        && b0[0].is_finite()
                        && b0[1].is_finite()
                        && t1[0].is_finite()
                        && t1[1].is_finite()
                        && b1[0].is_finite()
                        && b1[1].is_finite();
                    let is_pd = |tp: [f64; 2], bp: [f64; 2], td: [f64; 2], bd: [f64; 2]| {
                        tp[0] - bp[0] >= 0.35
                            && bp[1] - tp[1] >= 0.45
                            && bd[0] - td[0] >= 0.25
                            && bd[1] - td[1] >= 0.15
                    };
                    if finite
                        && (t0[0] - t1[0]).hypot(t0[1] - t1[1]) <= 0.22
                        && (b0[0] - b1[0]).abs() >= 0.80
                        && (is_pd(t0, b0, t1, b1) || is_pd(t1, b1, t0, b0))
                    {
                        for si in b.idxs.iter().copied() {
                            let mut left = f64::INFINITY;
                            let mut top = f64::INFINITY;
                            let mut right = f64::NEG_INFINITY;
                            let mut bottom = f64::NEG_INFINITY;
                            for &p in &sub[si] {
                                left = left.min(p[0]);
                                top = top.min(p[1]);
                                right = right.max(p[0]);
                                bottom = bottom.max(p[1]);
                            }
                            cell.push(GroupEntry {
                                left,
                                top,
                                right,
                                bottom,
                                idxs: vec![si],
                            });
                        }
                        split = true;
                    }
                }
            }
            if !split {
                cell.push(b);
            }
        }
        if !(5..=8).contains(&cell.len()) {
            return false;
        }
        let mut c_left = f64::INFINITY;
        let mut c_top = f64::INFINITY;
        let mut c_right = f64::NEG_INFINITY;
        let mut c_bottom = f64::NEG_INFINITY;
        for b in &cell {
            c_left = c_left.min(b.left);
            c_top = c_top.min(b.top);
            c_right = c_right.max(b.right);
            c_bottom = c_bottom.max(b.bottom);
        }
        let cw = c_right - c_left;
        let ch = c_bottom - c_top;
        if !(c_left.is_finite()
            && c_top.is_finite()
            && c_right.is_finite()
            && c_bottom.is_finite()
            && cw.is_finite()
            && ch.is_finite()
            && cw >= 1.50
            && ch >= 1.50
            && ch >= 0.45 * cw
            && ch <= 3.20 * cw)
        {
            return false;
        }
        let mut stub_ids = Vec::new();
        let mut core_ids = Vec::new();
        for (i, b) in cell.iter().enumerate() {
            if (b.right - b.left) <= 0.12 * cw && (b.bottom - b.top) <= 0.06 * ch {
                stub_ids.push(i);
            } else {
                core_ids.push(i);
            }
        }
        if !allow_stub && !stub_ids.is_empty() {
            return false;
        }
        let stub_ok = stub_ids.len() <= 1
            && (5..=7).contains(&core_ids.len())
            && stub_ids.iter().all(|&st| {
                let sb = &cell[st];
                core_ids.iter().any(|&ci| {
                    let cb = &cell[ci];
                    sb.left <= cb.right + 0.10 * cw
                        && sb.right >= cb.left - 0.10 * cw
                        && sb.top <= cb.bottom + 0.09 * ch
                        && sb.bottom >= cb.top - 0.09 * ch
                })
            });
        if !stub_ok {
            return false;
        }

        let nbox = |i: usize| -> (f64, f64, f64, f64) {
            let b = &cell[i];
            (
                (b.left - c_left) / cw,
                (b.top - c_top) / ch,
                (b.right - c_left) / cw,
                (b.bottom - c_top) / ch,
            )
        };
        let is_finite_box = |b: (f64, f64, f64, f64)| {
            b.0.is_finite() && b.1.is_finite() && b.2.is_finite() && b.3.is_finite()
        };
        let nends = |i: usize| -> Option<([f64; 2], [f64; 2])> {
            let first_si = *cell[i].idxs.first()?;
            let last_si = *cell[i].idxs.last()?;
            let p0 = *sub[first_si].first()?;
            let p1 = *sub[last_si].last()?;
            let n0 = [(p0[0] - c_left) / cw, (p0[1] - c_top) / ch];
            let n1 = [(p1[0] - c_left) / cw, (p1[1] - c_top) / ch];
            if n0[0].is_finite() && n0[1].is_finite() && n1[0].is_finite() && n1[1].is_finite() {
                Some((n0, n1))
            } else {
                None
            }
        };
        let top_stem_vertical = |i: usize, ut_x: f64, hcy: f64| -> bool {
            let mut saw_upper = false;
            let mut min_ny = f64::INFINITY;
            for &si in &cell[i].idxs {
                for p in &sub[si] {
                    let nx = (p[0] - c_left) / cw;
                    let ny = (p[1] - c_top) / ch;
                    if !(nx.is_finite() && ny.is_finite()) {
                        return false;
                    }
                    if ny <= hcy - 0.02 {
                        saw_upper = true;
                        min_ny = min_ny.min(ny);
                        if (nx - ut_x).abs() > 0.24 {
                            return false;
                        }
                    }
                }
            }
            saw_upper && min_ny.is_finite() && min_ny <= hcy - 0.12
        };
        let valid_ld_only = |ldi: usize, pivot_x: f64, hcy: f64, hb_top: Option<f64>| -> bool {
            let ldb = nbox(ldi);
            let Some((ld0, ld1)) = nends(ldi) else {
                return false;
            };
            let (ldt, ldbot) = if ld0[1] <= ld1[1] {
                (ld0, ld1)
            } else {
                (ld1, ld0)
            };
            let ld_cx = 0.5 * (ldb.0 + ldb.2);
            let above_bar = hb_top.is_none_or(|ht| ldb.3 <= ht + 0.10);
            is_finite_box(ldb)
                && ldb.1 <= 0.32
                && ldb.1 <= hcy - 0.10
                && ldb.3 <= hcy + 0.06
                && above_bar
                && (ldb.2 - ldb.0) <= 0.38
                && (ldb.3 - ldb.1) <= 0.34
                && ldbot[0] >= ldt[0] + 0.03
                && ldbot[1] >= ldt[1] + 0.05
                && ldb.2 <= pivot_x + 0.08
                && ld_cx <= pivot_x - 0.04
        };
        let valid_ld_rp =
            |ldi: usize, rpi: usize, pivot_x: f64, hb_top: f64, hcy: f64, v_top: f64| -> bool {
                if !valid_ld_only(ldi, pivot_x, hcy, Some(hb_top)) {
                    return false;
                }
                let ldb = nbox(ldi);
                let rpb = nbox(rpi);
                let Some((rp0, rp1)) = nends(rpi) else {
                    return false;
                };
                let (rpt, rpbot) = if rp0[1] <= rp1[1] {
                    (rp0, rp1)
                } else {
                    (rp1, rp0)
                };
                let ld_cx = 0.5 * (ldb.0 + ldb.2);
                let rp_cx = 0.5 * (rpb.0 + rpb.2);
                is_finite_box(rpb)
                    && rpb.1 <= 0.32
                    && rpb.1 <= hcy - 0.10
                    && rpb.3 <= hcy + 0.08
                    && rpb.3 <= hb_top + 0.10
                    && (rpb.2 - rpb.0) <= 0.38
                    && (rpb.3 - rpb.1) <= 0.38
                    && rpt[0] >= rpbot[0] + 0.03
                    && rpbot[1] >= rpt[1] + 0.06
                    && rpb.0 >= pivot_x - 0.06
                    && rp_cx >= pivot_x + 0.04
                    && ld_cx + 0.14 <= rp_cx
                    && v_top <= hcy - 0.16
                    && ldb.1.min(rpb.1) + hcy <= 0.61
            };
        type NormBox = (f64, f64, f64, f64);
        let valid_h = |hi: usize| -> Option<(NormBox, f64, f64)> {
            let hb = nbox(hi);
            let hw = hb.2 - hb.0;
            let hh = hb.3 - hb.1;
            let (h0, h1) = nends(hi)?;
            let hdx = (h1[0] - h0[0]).abs();
            let hdy = (h1[1] - h0[1]).abs();
            let hcy = 0.5 * (hb.1 + hb.3);
            if is_finite_box(hb)
                && hh <= 0.18
                && hw >= 0.58
                && hdx >= 0.50
                && hdy <= 0.28 * hdx
                && hb.0 <= 0.24
                && hb.2 >= 0.68
                && hb.1 >= 0.22
                && hb.3 <= 0.60
            {
                Some((hb, hw, hcy))
            } else {
                None
            }
        };
        let valid_pie_na = |pi: usize, di: usize, pivot_x: f64, hcy: f64, hb_top: f64| -> bool {
            let pb = nbox(pi);
            let db = nbox(di);
            let (Some((p0, p1)), Some((d0, d1))) = (nends(pi), nends(di)) else {
                return false;
            };
            let (pt, pbot) = if p0[1] <= p1[1] { (p0, p1) } else { (p1, p0) };
            let (dt, dbot) = if d0[1] <= d1[1] { (d0, d1) } else { (d1, d0) };
            is_finite_box(pb)
                && is_finite_box(db)
                && pt[0] >= pbot[0] + 0.14
                && pbot[1] >= pt[1] + 0.18
                && pb.0 <= 0.16
                && pb.2 <= pivot_x + 0.22
                && pt[0] >= pivot_x - 0.22
                && pt[0] <= pivot_x + 0.22
                && pb.1 >= hb_top - 0.04
                && pb.1 >= hcy - 0.04
                && pb.1 <= hcy + 0.30
                && pb.3 >= 0.58
                && dbot[0] >= dt[0] + 0.08
                && dbot[1] >= dt[1] + 0.05
                && db.0 >= pivot_x - 0.16
                && db.2 >= 0.64
                && dt[0] >= pivot_x - 0.16
                && dt[0] <= pivot_x + 0.28
                && db.1 >= hcy - 0.04
                && db.1 <= hcy + 0.30
                && db.3 <= 1.00
                && pb.0 <= db.0 - 0.16
                && pb.2 <= db.2 - 0.16
        };
        let valid_rp_hl = |i: usize| -> Option<(NormBox, f64)> {
            let b = nbox(i);
            let (p0, p1) = nends(i)?;
            let (pt, pl) = if p0[1] <= p1[1] { (p0, p1) } else { (p1, p0) };
            if !(is_finite_box(b)
                && b.0 <= 0.20
                && b.1 <= 0.30
                && (0.28..=0.58).contains(&b.3)
                && pt[0] >= 0.50
                && pt[1] <= 0.30
                && pl[0] <= 0.22
                && (0.28..=0.58).contains(&pl[1])
                && pt[0] - pl[0] >= 0.32)
            {
                return None;
            }
            if cell[i].idxs.len() != 1 {
                return None;
            }
            let mut pts: Vec<[f64; 2]> = sub[cell[i].idxs[0]]
                .iter()
                .map(|p| [(p[0] - c_left) / cw, (p[1] - c_top) / ch])
                .collect();
            if pts.len() < 4 || !pts.iter().all(|p| p[0].is_finite() && p[1].is_finite()) {
                return None;
            }
            if pts[0][1] > pts[pts.len() - 1][1] {
                pts.reverse();
            }
            let max_y = pts.iter().map(|p| p[1]).fold(f64::NEG_INFINITY, f64::max);
            if !max_y.is_finite() {
                return None;
            }
            let flat_start = pts.iter().position(|p| p[1] >= max_y - 0.08)?;
            if flat_start == 0 || flat_start >= pts.len() - 1 {
                return None;
            }
            let [bx, by] = pts[flat_start];
            if bx <= pt[0] - 0.08
                && by >= pt[1] + 0.12
                && by <= max_y + 0.02
                && bx - pl[0] >= 0.15
                && pts[..=flat_start].iter().all(|p| {
                    p[1] >= pt[1] - 0.06
                        && p[1] <= by + 0.06
                        && p[0] >= bx - 0.12
                        && p[0] <= pt[0] + 0.06
                })
                && pts[flat_start..].iter().all(|p| (p[1] - by).abs() <= 0.10)
            {
                Some((b, by))
            } else {
                None
            }
        };

        let mut matches: Vec<Vec<usize>> = Vec::new();
        if core_ids.len() == 6 {
            for &hi in &core_ids {
                let Some((hb, hw, hcy)) = valid_h(hi) else {
                    continue;
                };
                // Form A: intact 6-core `[ld, rp, h, v, pie, na/dot]`.
                for &vi in &core_ids {
                    if vi == hi {
                        continue;
                    }
                    let vb = nbox(vi);
                    let vw = vb.2 - vb.0;
                    let vh = vb.3 - vb.1;
                    let Some((v0, v1)) = nends(vi) else {
                        continue;
                    };
                    let (vt, vbot) = if v0[1] <= v1[1] { (v0, v1) } else { (v1, v0) };
                    let vdy = vbot[1] - vt[1];
                    let vdx = (vbot[0] - vt[0]).abs();
                    let vcx = 0.5 * (vb.0 + vb.2);
                    if !(is_finite_box(vb)
                        && vw <= 0.28
                        && vh >= 0.68
                        && vb.1 <= 0.14
                        && vb.1 <= hcy - 0.16
                        && vb.3 >= 0.84
                        && (vb.3 - vbot[1]) <= 0.045
                        && vdy >= 0.64
                        && vdx <= 0.32 * vdy
                        && (0.28..=0.78).contains(&vcx)
                        && vcx >= hb.0 + 0.20 * hw
                        && vcx <= hb.2 - 0.12 * hw)
                    {
                        continue;
                    }
                    let rem: Vec<usize> = core_ids
                        .iter()
                        .copied()
                        .filter(|&i| i != hi && i != vi)
                        .collect();
                    for &ldi in &rem {
                        for &rpi in &rem {
                            if rpi == ldi || !valid_ld_rp(ldi, rpi, vcx, hb.1, hcy, vb.1) {
                                continue;
                            }
                            let rem2: Vec<usize> = rem
                                .iter()
                                .copied()
                                .filter(|&i| i != ldi && i != rpi)
                                .collect();
                            for &pi in &rem2 {
                                let Some(&di) = rem2.iter().find(|&&i| i != pi) else {
                                    continue;
                                };
                                if valid_pie_na(pi, di, vcx, hcy, hb.1) {
                                    matches.push(vec![ldi, rpi, hi, vi, pi, di]);
                                }
                            }
                        }
                    }
                }
                // Form B: split-`v` 6-core `[ld, rp, h, up_v_pie, low_v, na/dot]`.
                for &ui in &core_ids {
                    if ui == hi {
                        continue;
                    }
                    let ub = nbox(ui);
                    let Some((u0, u1)) = nends(ui) else {
                        continue;
                    };
                    let (ut, ubot) = if u0[1] <= u1[1] { (u0, u1) } else { (u1, u0) };
                    if !(is_finite_box(ub)
                        && ub.0 <= 0.16
                        && ub.1 <= 0.14
                        && ub.1 <= hcy - 0.16
                        && ub.2 <= ut[0] + 0.18
                        && ub.3 >= 0.58
                        && ub.3 <= 0.88
                        && ut[0] >= ubot[0] + 0.16
                        && ubot[1] >= ut[1] + 0.46
                        && (0.26..=0.80).contains(&ut[0])
                        && ut[0] >= hb.0 + 0.16 * hw
                        && ut[0] <= hb.2 + 0.04 * hw
                        && top_stem_vertical(ui, ut[0], hcy))
                    {
                        continue;
                    }
                    let rem: Vec<usize> = core_ids
                        .iter()
                        .copied()
                        .filter(|&i| i != hi && i != ui)
                        .collect();
                    for &lvi in &rem {
                        let lvb = nbox(lvi);
                        let Some((lv0, lv1)) = nends(lvi) else {
                            continue;
                        };
                        let (lvt, lvbot) = if lv0[1] <= lv1[1] {
                            (lv0, lv1)
                        } else {
                            (lv1, lv0)
                        };
                        let lv_dy = lvbot[1] - lvt[1];
                        let lv_dx = (lvbot[0] - lvt[0]).abs();
                        if !(is_finite_box(lvb)
                            && (lvb.2 - lvb.0) <= 0.26
                            && lvb.1 >= hcy - 0.06
                            && lvb.1 <= hcy + 0.34
                            && (lvb.3 - lvb.1) >= 0.34
                            && lvb.3 >= 0.90
                            && lvb.3 >= ub.3 + 0.08
                            && lv_dy >= 0.30
                            && lv_dx <= 0.32 * lv_dy
                            && (lvt[0] - ut[0]).abs() <= 0.22)
                        {
                            continue;
                        }
                        let rem2: Vec<usize> = rem.iter().copied().filter(|&i| i != lvi).collect();
                        for &ldi in &rem2 {
                            for &rpi in &rem2 {
                                if rpi == ldi || !valid_ld_rp(ldi, rpi, ut[0], hb.1, hcy, ub.1) {
                                    continue;
                                }
                                let Some(&di) = rem2.iter().find(|&&i| i != ldi && i != rpi) else {
                                    continue;
                                };
                                let db = nbox(di);
                                let Some((d0, d1)) = nends(di) else {
                                    continue;
                                };
                                let (dt, dbot) = if d0[1] <= d1[1] { (d0, d1) } else { (d1, d0) };
                                if is_finite_box(db)
                                    && dbot[0] >= dt[0] + 0.08
                                    && dbot[1] >= dt[1] + 0.05
                                    && db.0 >= ut[0] - 0.16
                                    && db.2 >= 0.64
                                    && dt[0] >= ut[0] - 0.16
                                    && dt[0] <= ut[0] + 0.28
                                    && db.1 >= hcy - 0.04
                                    && db.1 <= hcy + 0.30
                                    && db.3 <= 1.00
                                    && ub.0 <= db.0 - 0.16
                                {
                                    matches.push(vec![ldi, rpi, hi, ui, lvi, di]);
                                }
                            }
                        }
                    }
                }
            }
            // Form E6: 6-core fused `rp_hl` + `hr` `[ld, rp_hl, hr, v, pie, na/dot]`.
            for &rphi in &core_ids {
                let Some((rhb, by)) = valid_rp_hl(rphi) else {
                    continue;
                };
                for &hri in &core_ids {
                    if hri == rphi {
                        continue;
                    }
                    let hrb = nbox(hri);
                    let hrw = hrb.2 - hrb.0;
                    let hrh = hrb.3 - hrb.1;
                    let Some((hr0, hr1)) = nends(hri) else {
                        continue;
                    };
                    let hrdx = (hr1[0] - hr0[0]).abs();
                    let hrdy = (hr1[1] - hr0[1]).abs();
                    let hrcy = 0.5 * (hrb.1 + hrb.3);
                    if !(is_finite_box(hrb)
                        && hrb.2 >= 0.72
                        && hrw >= 0.16
                        && hrh <= 0.16
                        && hrdx >= 0.14
                        && hrdy <= 0.30 * hrdx
                        && (hrcy - by).abs() <= 0.12
                        && hrb.0 >= rhb.0 + 0.25)
                    {
                        continue;
                    }
                    let hcy = 0.5 * (by + hrcy);
                    for &vi in &core_ids {
                        if vi == rphi || vi == hri {
                            continue;
                        }
                        let vb = nbox(vi);
                        let vw = vb.2 - vb.0;
                        let vh = vb.3 - vb.1;
                        let Some((v0, v1)) = nends(vi) else {
                            continue;
                        };
                        let (vt, vbot) = if v0[1] <= v1[1] { (v0, v1) } else { (v1, v0) };
                        let vdy = vbot[1] - vt[1];
                        let vdx = (vbot[0] - vt[0]).abs();
                        let vcx = 0.5 * (vb.0 + vb.2);
                        if !(is_finite_box(vb)
                            && vw <= 0.28
                            && vh >= 0.68
                            && vb.1 <= 0.14
                            && vb.1 <= hcy - 0.16
                            && vb.3 >= 0.84
                            && (vb.3 - vbot[1]) <= 0.045
                            && vdy >= 0.64
                            && vdx <= 0.32 * vdy
                            && (0.28..=0.78).contains(&vcx)
                            && hrb.0 >= vcx - 0.12)
                        {
                            continue;
                        }
                        let rem: Vec<usize> = core_ids
                            .iter()
                            .copied()
                            .filter(|&i| i != rphi && i != hri && i != vi)
                            .collect();
                        for &ldi in &rem {
                            if !valid_ld_only(ldi, vcx, hcy, None) {
                                continue;
                            }
                            let rem2: Vec<usize> =
                                rem.iter().copied().filter(|&i| i != ldi).collect();
                            for &pi in &rem2 {
                                let Some(&di) = rem2.iter().find(|&&i| i != pi) else {
                                    continue;
                                };
                                if valid_pie_na(pi, di, vcx, hcy, by - 0.06) {
                                    matches.push(vec![ldi, rphi, hri, vi, pi, di]);
                                }
                            }
                        }
                    }
                }
            }
        } else if core_ids.len() == 7 {
            // Form C: 7-core split-`h` `[ld, rp, hl, hr, v, pie, na/dot]`.
            for &hli in &core_ids {
                let hlb = nbox(hli);
                let hlw = hlb.2 - hlb.0;
                let hlh = hlb.3 - hlb.1;
                let Some((hl0, hl1)) = nends(hli) else {
                    continue;
                };
                let hldx = (hl1[0] - hl0[0]).abs();
                let hldy = (hl1[1] - hl0[1]).abs();
                let hlcy = 0.5 * (hlb.1 + hlb.3);
                if !(is_finite_box(hlb)
                    && hlb.0 <= 0.24
                    && hlw >= 0.20
                    && hlh <= 0.16
                    && hldx >= 0.16
                    && hldy <= 0.30 * hldx
                    && hlb.1 >= 0.22
                    && hlb.3 <= 0.60)
                {
                    continue;
                }
                for &hri in &core_ids {
                    if hri == hli {
                        continue;
                    }
                    let hrb = nbox(hri);
                    let hrw = hrb.2 - hrb.0;
                    let hrh = hrb.3 - hrb.1;
                    let Some((hr0, hr1)) = nends(hri) else {
                        continue;
                    };
                    let hrdx = (hr1[0] - hr0[0]).abs();
                    let hrdy = (hr1[1] - hr0[1]).abs();
                    let hrcy = 0.5 * (hrb.1 + hrb.3);
                    let hb_left = hlb.0;
                    let hb_right = hrb.2;
                    let hb_top = hlb.1.min(hrb.1);
                    let hw = hb_right - hb_left;
                    let hcy = 0.5 * (hlcy + hrcy);
                    if !(is_finite_box(hrb)
                        && hrb.2 >= 0.68
                        && hrw >= 0.20
                        && hrh <= 0.16
                        && hrdx >= 0.16
                        && hrdy <= 0.30 * hrdx
                        && hrb.1 >= 0.22
                        && hrb.3 <= 0.60
                        && hlb.0 < hrb.0
                        && hlb.2 <= hrb.0 + 0.08
                        && hw >= 0.60
                        && (hlcy - hrcy).abs() <= 0.12)
                    {
                        continue;
                    }
                    for &vi in &core_ids {
                        if vi == hli || vi == hri {
                            continue;
                        }
                        let vb = nbox(vi);
                        let vw = vb.2 - vb.0;
                        let vh = vb.3 - vb.1;
                        let Some((v0, v1)) = nends(vi) else {
                            continue;
                        };
                        let (vt, vbot) = if v0[1] <= v1[1] { (v0, v1) } else { (v1, v0) };
                        let vdy = vbot[1] - vt[1];
                        let vdx = (vbot[0] - vt[0]).abs();
                        let vcx = 0.5 * (vb.0 + vb.2);
                        if !(is_finite_box(vb)
                            && vw <= 0.28
                            && vh >= 0.68
                            && vb.1 <= 0.14
                            && vb.1 <= hcy - 0.16
                            && vb.3 >= 0.84
                            && (vb.3 - vbot[1]) <= 0.045
                            && vdy >= 0.64
                            && vdx <= 0.32 * vdy
                            && (0.28..=0.78).contains(&vcx)
                            && vcx >= hb_left + 0.20 * hw
                            && vcx <= hb_right - 0.12 * hw
                            && hlb.2 <= vcx + 0.14
                            && hrb.0 >= vcx - 0.14)
                        {
                            continue;
                        }
                        let rem: Vec<usize> = core_ids
                            .iter()
                            .copied()
                            .filter(|&i| i != hli && i != hri && i != vi)
                            .collect();
                        for &ldi in &rem {
                            for &rpi in &rem {
                                if rpi == ldi || !valid_ld_rp(ldi, rpi, vcx, hb_top, hcy, vb.1) {
                                    continue;
                                }
                                let rem2: Vec<usize> = rem
                                    .iter()
                                    .copied()
                                    .filter(|&i| i != ldi && i != rpi)
                                    .collect();
                                for &pi in &rem2 {
                                    let Some(&di) = rem2.iter().find(|&&i| i != pi) else {
                                        continue;
                                    };
                                    if valid_pie_na(pi, di, vcx, hcy, hb_top) {
                                        matches.push(vec![ldi, rpi, hli, hri, vi, pi, di]);
                                    }
                                }
                            }
                        }
                    }
                }
            }
            // Form D: 7-core split-`v` `[ld, rp, h, up_v, low_v, pie, na/dot]`.
            for &hi in &core_ids {
                let Some((hb, hw, hcy)) = valid_h(hi) else {
                    continue;
                };
                for &uvi in &core_ids {
                    if uvi == hi {
                        continue;
                    }
                    let uvb = nbox(uvi);
                    let Some((uv0, uv1)) = nends(uvi) else {
                        continue;
                    };
                    let (uvt, uvbot) = if uv0[1] <= uv1[1] {
                        (uv0, uv1)
                    } else {
                        (uv1, uv0)
                    };
                    let uv_dy = uvbot[1] - uvt[1];
                    let uv_dx = (uvbot[0] - uvt[0]).abs();
                    let uvcx = 0.5 * (uvb.0 + uvb.2);
                    if !(is_finite_box(uvb)
                        && (uvb.2 - uvb.0) <= 0.22
                        && uvb.1 <= 0.14
                        && uvb.1 <= hcy - 0.16
                        && uvb.3 >= hb.1 - 0.08
                        && uvb.3 <= hb.3 + 0.08
                        && uv_dy >= 0.14
                        && uv_dx <= 0.35 * uv_dy
                        && (0.28..=0.78).contains(&uvcx)
                        && uvcx >= hb.0 + 0.20 * hw
                        && uvcx <= hb.2 - 0.12 * hw)
                    {
                        continue;
                    }
                    for &lvi in &core_ids {
                        if lvi == hi || lvi == uvi {
                            continue;
                        }
                        let lvb = nbox(lvi);
                        let Some((lv0, lv1)) = nends(lvi) else {
                            continue;
                        };
                        let (lvt, lvbot) = if lv0[1] <= lv1[1] {
                            (lv0, lv1)
                        } else {
                            (lv1, lv0)
                        };
                        let lv_dy = lvbot[1] - lvt[1];
                        let lv_dx = (lvbot[0] - lvt[0]).abs();
                        let lvcx = 0.5 * (lvb.0 + lvb.2);
                        if !(is_finite_box(lvb)
                            && (lvb.2 - lvb.0) <= 0.24
                            && lvb.1 >= hb.1 - 0.06
                            && lvb.1 <= hb.3 + 0.12
                            && lvb.3 >= 0.84
                            && (lvb.3 - lvbot[1]) <= 0.045
                            && lv_dy >= 0.34
                            && lv_dx <= 0.32 * lv_dy
                            && (lvcx - uvcx).abs() <= 0.16)
                        {
                            continue;
                        }
                        let pivot_x = 0.5 * (uvcx + lvcx);
                        let rem: Vec<usize> = core_ids
                            .iter()
                            .copied()
                            .filter(|&i| i != hi && i != uvi && i != lvi)
                            .collect();
                        for &ldi in &rem {
                            for &rpi in &rem {
                                if rpi == ldi || !valid_ld_rp(ldi, rpi, pivot_x, hb.1, hcy, uvb.1) {
                                    continue;
                                }
                                let rem2: Vec<usize> = rem
                                    .iter()
                                    .copied()
                                    .filter(|&i| i != ldi && i != rpi)
                                    .collect();
                                for &pi in &rem2 {
                                    let Some(&di) = rem2.iter().find(|&&i| i != pi) else {
                                        continue;
                                    };
                                    if valid_pie_na(pi, di, pivot_x, hcy, hb.1) {
                                        matches.push(vec![ldi, rpi, hi, uvi, lvi, pi, di]);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        } else {
            // Form E: 5-core fused `rp_h` `[ld, rp_h, v, pie, na/dot]`.
            for &rphi in &core_ids {
                let Some((rhb, by)) = valid_rp_hl(rphi) else {
                    continue;
                };
                if rhb.2 < 0.72 {
                    continue;
                }
                let hcy = by;
                for &vi in &core_ids {
                    if vi == rphi {
                        continue;
                    }
                    let vb = nbox(vi);
                    let vw = vb.2 - vb.0;
                    let vh = vb.3 - vb.1;
                    let Some((v0, v1)) = nends(vi) else {
                        continue;
                    };
                    let (vt, vbot) = if v0[1] <= v1[1] { (v0, v1) } else { (v1, v0) };
                    let vdy = vbot[1] - vt[1];
                    let vdx = (vbot[0] - vt[0]).abs();
                    let vcx = 0.5 * (vb.0 + vb.2);
                    if !(is_finite_box(vb)
                        && vw <= 0.28
                        && vh >= 0.68
                        && vb.1 <= 0.14
                        && vb.1 <= hcy - 0.16
                        && vb.3 >= 0.84
                        && (vb.3 - vbot[1]) <= 0.045
                        && vdy >= 0.64
                        && vdx <= 0.32 * vdy
                        && (0.28..=0.78).contains(&vcx))
                    {
                        continue;
                    }
                    let rem: Vec<usize> = core_ids
                        .iter()
                        .copied()
                        .filter(|&i| i != rphi && i != vi)
                        .collect();
                    for &ldi in &rem {
                        if !valid_ld_only(ldi, vcx, hcy, None) {
                            continue;
                        }
                        let rem2: Vec<usize> = rem.iter().copied().filter(|&i| i != ldi).collect();
                        for &pi in &rem2 {
                            let Some(&di) = rem2.iter().find(|&&i| i != pi) else {
                                continue;
                            };
                            if valid_pie_na(pi, di, vcx, hcy, by - 0.06) {
                                matches.push(vec![ldi, rphi, vi, pi, di]);
                            }
                        }
                    }
                }
            }
        }
        if matches.len() != 1 {
            return false;
        }
        let mut seq = matches.pop().unwrap();
        for &st_id in &stub_ids {
            let sb = &cell[st_id];
            let (sx, sy) = (0.5 * (sb.left + sb.right), 0.5 * (sb.top + sb.bottom));
            let best_pos = seq
                .iter()
                .enumerate()
                .min_by(|(_, a), (_, b)| {
                    let dist2 = |ci: usize| {
                        let cb = &cell[ci];
                        let px = sx.clamp(cb.left, cb.right);
                        let py = sy.clamp(cb.top, cb.bottom);
                        (sx - px).powi(2) + (sy - py).powi(2)
                    };
                    dist2(**a).total_cmp(&dist2(**b))
                })
                .map(|(pos, _)| pos)
                .unwrap_or(seq.len() - 1);
            seq.insert(best_pos + 1, st_id);
        }
        allow_any_order || seq.iter().copied().eq(0..cell.len())
    };

    let idx_of = |c: char| targets.iter().position(|&x| x == c).unwrap();
    let negs: Vec<char> =
        "木林森树校机格板材根禾和种科秋称积程稳秒来束果东本未末朱矢失牛生午千升手毛不大太犬天夫央夹水永求救小少火炎灯烧炒平半羊兰"
            .chars()
            .collect();
    assert_eq!(negs.len(), 60);

    type MiCfg<'a> = (&'a str, f32, bool, &'a [(char, usize, usize, bool)]);
    let configs: &[MiCfg<'_>] = &[
        ("64_def", 64.0, false, &[('继', 7, 13, false)]),
        (
            "80_def",
            80.0,
            false,
            &[
                ('精', 1, 7, false),
                ('糖', 0, 6, false),
                ('料', 0, 6, true),
                ('粥', 3, 9, false),
                ('糠', 0, 6, false),
                ('糯', 0, 6, false),
                ('嶙', 3, 9, false),
            ],
        ),
        (
            "64_m14",
            64.0,
            true,
            &[
                ('精', 1, 8, false),
                ('料', 0, 6, false),
                ('谜', 2, 8, false),
                ('遴', 1, 7, false),
            ],
        ),
        (
            "80_m14",
            80.0,
            true,
            &[
                ('米', 0, 7, true),
                ('粉', 0, 5, false),
                ('精', 0, 7, true),
                ('糖', 0, 6, false),
                ('料', 0, 5, false),
                ('粘', 0, 6, true),
                ('糠', 0, 6, false),
                ('糯', 0, 6, false),
            ],
        ),
    ];

    for &(label, font_size, margin_14mm, positives) in configs {
        let pages = run_pages(text.clone(), font_size, 7, margin_14mm);
        for &(ch, start, end, allow_stub) in positives {
            let st = &pages[idx_of(ch)];
            assert!(
                check_mi_subcell(&st[start..end], false, allow_stub),
                "{ch} ({label}) slice {start}..{end} failed Rule 0a-32 order check"
            );
        }
        if label == "80_def" {
            let pie = &pages[idx_of('料')][4];
            assert!(
                pie.last().unwrap()[0] < pie[0][0] && pie.last().unwrap()[1] > pie[0][1],
                "料 (80_def) stroke 4 (撇) must travel top-right -> bottom-left in Y-down: {pie:?}"
            );
        }
        if label == "80_m14" {
            let pie_fen = &pages[idx_of('粉')][3];
            assert!(
                pie_fen.last().unwrap()[0] < pie_fen[0][0]
                    && pie_fen.last().unwrap()[1] > pie_fen[0][1],
                "粉 (80_m14) stroke 3 (撇) must travel top-right -> bottom-left in Y-down: {pie_fen:?}"
            );
            let pie_mi = &pages[idx_of('米')][5];
            assert!(
                pie_mi.last().unwrap()[0] < pie_mi[0][0]
                    && pie_mi.last().unwrap()[1] > pie_mi[0][1],
                "米 (80_m14) stroke 5 (撇) must travel top-right -> bottom-left in Y-down: {pie_mi:?}"
            );
        }
        for &neg in &negs {
            let st = &pages[idx_of(neg)];
            if (5..=8).contains(&st.len()) {
                assert!(
                    !check_mi_subcell(st, true, true),
                    "{neg} ({label}) full glyph matched Rule 0a-32"
                );
            }
            for win_len in 5..=8 {
                if win_len > st.len() {
                    continue;
                }
                for start in 0..=(st.len() - win_len) {
                    let end = start + win_len;
                    if !separable(st, start, end) {
                        continue;
                    }
                    assert!(
                        !check_mi_subcell(&st[start..end], true, true),
                        "{neg} ({label}) separable window {start}..{end} matched Rule 0a-32"
                    );
                }
            }
        }
    }
}

#[test]
fn rule_0a33_shi_compounds_real_font_order() {
    use handwriting_core::writerstudio::{Compensation, Mode, Options, generate};
    use handwriting_core::{
        Cancellation, FontBook, LayoutStyle, Limits, Parameters, RenderRequest,
    };
    use serde_json::Value;
    use std::path::Path;

    let font_path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/font_assets/霞鹜文楷.ttf");
    let font_bytes = std::fs::read(&font_path).expect("bundled LXGW WenKai font");
    let fonts = FontBook::new(&font_bytes, &[]).expect("load FontBook");

    let run_pages =
        |text: String, font_size: f32, seed: u64, margin_14mm: bool| -> Vec<Vec<Vec<[f64; 2]>>> {
            let params = if margin_14mm {
                let scale = 1036.0f32 / 1000.0;
                Parameters {
                    width: Some(1036),
                    height: Some(420),
                    font_size: font_size * scale,
                    line_spacing: (font_size * 1.9).round() * scale,
                    left_margin: 98.0,
                    right_margin: 98.0,
                    top_margin: 98.0,
                    bottom_margin: 98.0,
                    layout_style: LayoutStyle::Homework,
                    strikethrough_probability: 0.0,
                    seed,
                    preview: false,
                    ..Parameters::default()
                }
            } else {
                Parameters {
                    width: Some(1000),
                    height: Some(405),
                    font_size,
                    line_spacing: (font_size * 1.9).round(),
                    layout_style: LayoutStyle::Homework,
                    strikethrough_probability: 0.0,
                    seed,
                    preview: false,
                    ..Parameters::default()
                }
            };
            let options = Options {
                width_mm: 148.0,
                pen_mm: 0.35,
                compensation: Compensation::Off,
                mode: Mode::Hybrid,
                dot_dab: false,
                page: None,
            };
            let req = RenderRequest {
                text,
                params,
                fonts: fonts.clone(),
                limits: Limits::default(),
                background: None,
                extra_backgrounds: Vec::new(),
            };
            let book = generate(&req, options, &Cancellation::default(), |_| Ok(())).unwrap();
            let mut buf = Vec::new();
            book.write_plotter_json(&mut buf, &Cancellation::default())
                .unwrap();
            let json: Value = serde_json::from_slice(&buf).unwrap();
            json["pages"]
                .as_array()
                .unwrap()
                .iter()
                .map(|pg| {
                    let mut out = Vec::new();
                    for blk in pg["blocks"].as_array().unwrap() {
                        for st in blk["strokes"].as_array().unwrap() {
                            if st["kind"].as_str() == Some("extra") {
                                continue;
                            }
                            let pts: Vec<[f64; 2]> = st["pts"]
                                .as_array()
                                .unwrap()
                                .iter()
                                .map(|p| [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()])
                                .collect();
                            if pts.len() >= 2 {
                                out.push(pts);
                            }
                        }
                    }
                    out
                })
                .collect()
        };

    // Exact 100-char stream shared with compare_corpus_r5.py (POS=40, NEG=60).
    let targets: Vec<char> =
        "饭饮饿饱饼饰饺馆馅馋馒饲饶蚀饵饥馄饨馍饽馏馑馔馐饪饬饯饷饴馁饫馂饳饻馀馇馉馊馎馈食余餐养针铜铁银钱钟钢锁往很待律他们作体伯伴住位狗猫狼猪猛猎猜独礼社视神初补衫被袖吹欢次歌欣包句勺勿夕名多外鲜鲁方施旅族"
            .chars()
            .collect();
    assert_eq!(targets.len(), 100);
    let text = targets
        .iter()
        .map(char::to_string)
        .collect::<Vec<_>>()
        .join("\n---\n");

    struct GroupEntry {
        left: f64,
        top: f64,
        right: f64,
        bottom: f64,
        idxs: Vec<usize>,
    }

    let uf_batches = |sub: &[Vec<[f64; 2]>]| -> Vec<GroupEntry> {
        let n = sub.len();
        let mut parent: Vec<usize> = (0..n).collect();
        let find = |p: &mut [usize], mut x: usize| -> usize {
            while p[x] != x {
                p[x] = p[p[x]];
                x = p[x];
            }
            x
        };
        let tol2 = 0.205_f64.powi(2);
        for (i, si) in sub.iter().enumerate() {
            let ei = [si[0], *si.last().unwrap()];
            for (j, sj) in sub.iter().enumerate().skip(i + 1) {
                let ej = [sj[0], *sj.last().unwrap()];
                if ei.iter().any(|p| {
                    ej.iter()
                        .any(|q| (p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2) <= tol2)
                }) {
                    let ri = find(&mut parent, i);
                    let rj = find(&mut parent, j);
                    if ri != rj {
                        parent[rj] = ri;
                    }
                }
            }
        }
        let mut group_order: Vec<usize> = Vec::new();
        let mut group_members: Vec<Vec<usize>> = Vec::new();
        for i in 0..n {
            let r = find(&mut parent, i);
            if let Some(pos) = group_order.iter().position(|&x| x == r) {
                group_members[pos].push(i);
            } else {
                group_order.push(r);
                group_members.push(vec![i]);
            }
        }
        group_members
            .into_iter()
            .map(|idxs| {
                let mut left = f64::INFINITY;
                let mut top = f64::INFINITY;
                let mut right = f64::NEG_INFINITY;
                let mut bottom = f64::NEG_INFINITY;
                for &idx in &idxs {
                    for &p in &sub[idx] {
                        left = left.min(p[0]);
                        top = top.min(p[1]);
                        right = right.max(p[0]);
                        bottom = bottom.max(p[1]);
                    }
                }
                GroupEntry {
                    left,
                    top,
                    right,
                    bottom,
                    idxs,
                }
            })
            .collect()
    };

    let separable = |all: &[Vec<[f64; 2]>], start: usize, end: usize| -> bool {
        let tol2 = 0.205_f64.powi(2);
        for si in all.iter().take(end).skip(start) {
            for (j, sj) in all.iter().enumerate() {
                if (start..end).contains(&j) {
                    continue;
                }
                for pa in [si[0], *si.last().unwrap()] {
                    for pb in [sj[0], *sj.last().unwrap()] {
                        if (pa[0] - pb[0]).powi(2) + (pa[1] - pb[1]).powi(2) <= tol2 {
                            return false;
                        }
                    }
                }
            }
        }
        true
    };

    // 1:1 mirror of `try_rule_0a33_shi` (JSON coordinates are already Y-down mm).
    let check_shi_subcell = |sub: &[Vec<[f64; 2]>],
                             allow_any_order: bool,
                             allow_stub: bool|
     -> Option<usize> {
        type NormBox = (f64, f64, f64, f64);

        let cell = uf_batches(sub);
        if !(3..=6).contains(&cell.len()) {
            return None;
        }
        let c_left = cell.iter().map(|b| b.left).fold(f64::INFINITY, f64::min);
        let c_top = cell.iter().map(|b| b.top).fold(f64::INFINITY, f64::min);
        let c_right = cell
            .iter()
            .map(|b| b.right)
            .fold(f64::NEG_INFINITY, f64::max);
        let c_bottom = cell
            .iter()
            .map(|b| b.bottom)
            .fold(f64::NEG_INFINITY, f64::max);
        let cw = c_right - c_left;
        let ch = c_bottom - c_top;
        if !(cw.is_finite()
            && ch.is_finite()
            && cw >= 1.20
            && ch >= 2.20
            && ch >= 1.28 * cw
            && ch <= 4.20 * cw)
        {
            return None;
        }
        let mut stub_ids = Vec::new();
        let mut core_ids = Vec::new();
        for (i, b) in cell.iter().enumerate() {
            if (b.right - b.left) <= 0.12 * cw && (b.bottom - b.top) <= 0.06 * ch {
                stub_ids.push(i);
            } else {
                core_ids.push(i);
            }
        }
        if (!allow_stub && !stub_ids.is_empty())
            || stub_ids.len() > 1
            || !(3..=5).contains(&core_ids.len())
        {
            return None;
        }
        if !stub_ids.iter().all(|&st| {
            let sb = &cell[st];
            core_ids.iter().any(|&ci| {
                let cb = &cell[ci];
                sb.left <= cb.right + 0.10 * cw
                    && sb.right >= cb.left - 0.10 * cw
                    && sb.top <= cb.bottom + 0.09 * ch
                    && sb.bottom >= cb.top - 0.09 * ch
            })
        }) {
            return None;
        }

        let nbox = |i: usize| -> NormBox {
            let b = &cell[i];
            (
                (b.left - c_left) / cw,
                (b.top - c_top) / ch,
                (b.right - c_left) / cw,
                (b.bottom - c_top) / ch,
            )
        };
        let is_finite_box =
            |b: NormBox| b.0.is_finite() && b.1.is_finite() && b.2.is_finite() && b.3.is_finite();
        let nends = |i: usize| -> Option<([f64; 2], [f64; 2])> {
            let p0 = sub[*cell[i].idxs.first()?][0];
            let p1 = *sub[*cell[i].idxs.last()?].last()?;
            let n0 = [(p0[0] - c_left) / cw, (p0[1] - c_top) / ch];
            let n1 = [(p1[0] - c_left) / cw, (p1[1] - c_top) / ch];
            if n0[0].is_finite() && n0[1].is_finite() && n1[0].is_finite() && n1[1].is_finite() {
                Some((n0, n1))
            } else {
                None
            }
        };

        let valid_pie = |i: usize| -> Option<(NormBox, [f64; 2], [f64; 2])> {
            let nb = nbox(i);
            let (p0, p1) = nends(i)?;
            let bw = nb.2 - nb.0;
            let bh = nb.3 - nb.1;
            let (t, bot) = if p0[1] <= p1[1] { (p0, p1) } else { (p1, p0) };
            if is_finite_box(nb)
                && nb.0 <= 0.10
                && nb.1 <= 0.14
                && (0.30..=0.78).contains(&nb.2)
                && (0.34..=0.68).contains(&nb.3)
                && bw >= 0.28
                && (0.32..=0.64).contains(&bh)
                && t[0] >= bot[0] + 0.24
                && bot[1] >= t[1] + 0.28
                && bot[0] <= 0.14
                && t[1] <= 0.16
            {
                Some((nb, t, bot))
            } else {
                None
            }
        };
        let valid_ti = |i: usize| -> Option<(NormBox, [f64; 2], [f64; 2])> {
            let nb = nbox(i);
            let (p0, p1) = nends(i)?;
            let bw = nb.2 - nb.0;
            let bh = nb.3 - nb.1;
            let (lpt, rpt) = if p0[0] <= p1[0] { (p0, p1) } else { (p1, p0) };
            if is_finite_box(nb)
                && (0.04..=0.62).contains(&nb.0)
                && nb.2 >= 0.56
                && nb.1 >= 0.62
                && nb.3 >= 0.78
                && bw >= 0.28
                && (0.06..=0.34).contains(&bh)
                && rpt[0] >= lpt[0] + 0.24
                && lpt[1] >= rpt[1] + 0.05
            {
                Some((nb, lpt, rpt))
            } else {
                None
            }
        };
        let valid_v = |i: usize| -> Option<(NormBox, [f64; 2], [f64; 2])> {
            let nb = nbox(i);
            let (p0, p1) = nends(i)?;
            let bw = nb.2 - nb.0;
            let bh = nb.3 - nb.1;
            let (t, bot) = if p0[1] <= p1[1] { (p0, p1) } else { (p1, p0) };
            if is_finite_box(nb)
                && (0.06..=0.62).contains(&nb.0)
                && nb.2 <= 0.76
                && (0.30..=0.60).contains(&nb.1)
                && nb.3 >= 0.78
                && bw <= 0.34
                && bh >= 0.34
                && bot[1] >= t[1] + 0.32
                && bot[0] >= t[0] - 0.16
                && bot[0] <= t[0] + 0.34
            {
                Some((nb, t, bot))
            } else {
                None
            }
        };
        let valid_hg = |i: usize| -> Option<NormBox> {
            let nb = nbox(i);
            let bw = nb.2 - nb.0;
            let bh = nb.3 - nb.1;
            if !(is_finite_box(nb)
                && (0.24..=0.66).contains(&nb.0)
                && nb.2 >= 0.66
                && (0.12..=0.38).contains(&nb.1)
                && (0.28..=0.56).contains(&nb.3)
                && bw >= 0.28
                && (0.10..=0.36).contains(&bh))
            {
                return None;
            }
            let mut has_ul = false;
            let mut has_ur = false;
            let mut has_hk = false;
            for &si in &cell[i].idxs {
                for p in &sub[si] {
                    let nx = (p[0] - c_left) / cw;
                    let ny = (p[1] - c_top) / ch;
                    if !(nx.is_finite() && ny.is_finite()) {
                        return None;
                    }
                    if nx <= nb.0 + 0.25 * bw && ny <= nb.1 + 0.45 * bh {
                        has_ul = true;
                    }
                    if nx >= nb.2 - 0.22 * bw && ny <= nb.1 + 0.48 * bh {
                        has_ur = true;
                    }
                    if nx >= nb.0 + 0.30 * bw && ny >= nb.3 - 0.22 * bh {
                        has_hk = true;
                    }
                }
            }
            if has_ul && has_ur && has_hk {
                Some(nb)
            } else {
                None
            }
        };
        let valid_hb_hh = |ihb: usize, ihh: usize| -> Option<NormBox> {
            let hb = nbox(ihb);
            let hh = nbox(ihh);
            let (hb0, hb1) = nends(ihb)?;
            let (hh0, hh1) = nends(ihh)?;
            let hbw = hb.2 - hb.0;
            let hbh = hb.3 - hb.1;
            let hhw = hh.2 - hh.0;
            let hhh = hh.3 - hh.1;
            let (l_hb, r_hb) = if hb0[0] <= hb1[0] {
                (hb0, hb1)
            } else {
                (hb1, hb0)
            };
            let (t_hh, b_hh) = if hh0[1] <= hh1[1] {
                (hh0, hh1)
            } else {
                (hh1, hh0)
            };
            if is_finite_box(hb)
                && is_finite_box(hh)
                && (0.24..=0.66).contains(&hb.0)
                && hb.2 >= 0.68
                && (0.12..=0.36).contains(&hb.1)
                && hbw >= 0.28
                && hbh <= 0.16
                && (r_hb[1] - l_hb[1]).abs() <= 0.12
                && hh.0 >= hb.0 + 0.12
                && hh.2 >= hb.2 - 0.16
                && hh.2 <= hb.2 + 0.12
                && hh.1 >= hb.1 - 0.04
                && hh.1 <= hb.3 + 0.08
                && (0.28..=0.56).contains(&hh.3)
                && hhw <= 0.36
                && (0.10..=0.34).contains(&hhh)
                && b_hh[1] >= t_hh[1] + 0.08
                && t_hh[0] >= b_hh[0] - 0.04
            {
                Some((
                    hb.0.min(hh.0),
                    hb.1.min(hh.1),
                    hb.2.max(hh.2),
                    hb.3.max(hh.3),
                ))
            } else {
                None
            }
        };
        let valid_hg_v = |i: usize| -> Option<NormBox> {
            let nb = nbox(i);
            let bw = nb.2 - nb.0;
            let bh = nb.3 - nb.1;
            if !(is_finite_box(nb)
                && (0.18..=0.62).contains(&nb.0)
                && nb.2 >= 0.66
                && (0.12..=0.38).contains(&nb.1)
                && nb.3 >= 0.80
                && bw >= 0.28
                && bh >= 0.52)
            {
                return None;
            }
            let mut has_ur = false;
            let mut saw_low = false;
            let mut low_min_x = f64::INFINITY;
            let mut low_max_x = f64::NEG_INFINITY;
            for &si in &cell[i].idxs {
                for p in &sub[si] {
                    let nx = (p[0] - c_left) / cw;
                    let ny = (p[1] - c_top) / ch;
                    if !(nx.is_finite() && ny.is_finite()) {
                        return None;
                    }
                    if nx >= nb.2 - 0.22 * bw && ny <= nb.1 + 0.25 * bh {
                        has_ur = true;
                    }
                    if ny >= nb.1 + 0.65 * bh {
                        saw_low = true;
                        low_min_x = low_min_x.min(nx);
                        low_max_x = low_max_x.max(nx);
                    }
                }
            }
            if has_ur && saw_low && low_max_x <= nb.2 - 0.06 && low_min_x <= 0.64 {
                Some(nb)
            } else {
                None
            }
        };
        let valid_vt = |i: usize| -> Option<NormBox> {
            let nb = nbox(i);
            let bw = nb.2 - nb.0;
            let bh = nb.3 - nb.1;
            if !(is_finite_box(nb)
                && (0.06..=0.56).contains(&nb.0)
                && nb.2 >= 0.56
                && (0.30..=0.60).contains(&nb.1)
                && nb.3 >= 0.82
                && bw >= 0.30
                && bh >= 0.36)
            {
                return None;
            }
            let mut has_top_l = false;
            let mut has_bot_l = false;
            let mut has_tip_r = false;
            for &si in &cell[i].idxs {
                for p in &sub[si] {
                    let nx = (p[0] - c_left) / cw;
                    let ny = (p[1] - c_top) / ch;
                    if !(nx.is_finite() && ny.is_finite()) {
                        return None;
                    }
                    if nx <= nb.0 + 0.35 * bw && ny <= nb.1 + 0.20 * bh {
                        has_top_l = true;
                    }
                    if nx <= nb.0 + 0.35 * bw && ny >= nb.3 - 0.18 * bh {
                        has_bot_l = true;
                    }
                    if nx >= nb.2 - 0.18 * bw && ny >= nb.1 + 0.35 * bh && ny <= nb.3 - 0.06 * bh {
                        has_tip_r = true;
                    }
                }
            }
            if has_top_l && has_bot_l && has_tip_r {
                Some(nb)
            } else {
                None
            }
        };

        let mut matches: Vec<Vec<usize>> = Vec::new();
        match core_ids.len() {
            4 => {
                for &ip in &core_ids {
                    let Some((pb, _, _)) = valid_pie(ip) else {
                        continue;
                    };
                    for &ihg in &core_ids {
                        if ihg == ip {
                            continue;
                        }
                        let Some(hg) = valid_hg(ihg) else {
                            continue;
                        };
                        if !(hg.1 >= pb.1 + 0.08
                            && hg.1 <= pb.3 - 0.04
                            && hg.0 >= pb.0 + 0.16
                            && hg.2 >= pb.2 + 0.08)
                        {
                            continue;
                        }
                        for &iv in &core_ids {
                            if iv == ip || iv == ihg {
                                continue;
                            }
                            let Some((vb, _, _)) = valid_v(iv) else {
                                continue;
                            };
                            if !(vb.1 >= hg.1 + 0.08 && vb.1 <= pb.3 + 0.10 && vb.2 <= hg.2 - 0.04)
                            {
                                continue;
                            }
                            let Some(&iti) =
                                core_ids.iter().find(|&&x| x != ip && x != ihg && x != iv)
                            else {
                                continue;
                            };
                            let Some((tb, lpt, _)) = valid_ti(iti) else {
                                continue;
                            };
                            if tb.1 >= hg.3 + 0.12 && lpt[0] <= vb.2 + 0.16 && tb.3 >= vb.3 - 0.14 {
                                matches.push(vec![ip, ihg, iv, iti]);
                            }
                        }
                    }
                }
            }
            5 => {
                for &ip in &core_ids {
                    let Some((pb, _, _)) = valid_pie(ip) else {
                        continue;
                    };
                    for &ihb in &core_ids {
                        if ihb == ip {
                            continue;
                        }
                        for &ihh in &core_ids {
                            if ihh == ip || ihh == ihb {
                                continue;
                            }
                            let Some(hg) = valid_hb_hh(ihb, ihh) else {
                                continue;
                            };
                            if !(hg.1 >= pb.1 + 0.08
                                && hg.1 <= pb.3 - 0.04
                                && hg.0 >= pb.0 + 0.16
                                && hg.2 >= pb.2 + 0.08)
                            {
                                continue;
                            }
                            for &iv in &core_ids {
                                if iv == ip || iv == ihb || iv == ihh {
                                    continue;
                                }
                                let Some((vb, _, _)) = valid_v(iv) else {
                                    continue;
                                };
                                if !(vb.1 >= hg.1 + 0.08
                                    && vb.1 <= pb.3 + 0.10
                                    && vb.2 <= hg.2 - 0.04)
                                {
                                    continue;
                                }
                                let Some(&iti) = core_ids
                                    .iter()
                                    .find(|&&x| x != ip && x != ihb && x != ihh && x != iv)
                                else {
                                    continue;
                                };
                                let Some((tb, lpt, _)) = valid_ti(iti) else {
                                    continue;
                                };
                                if tb.1 >= hg.3 + 0.12
                                    && lpt[0] <= vb.2 + 0.16
                                    && tb.3 >= vb.3 - 0.14
                                {
                                    matches.push(vec![ip, ihb, ihh, iv, iti]);
                                }
                            }
                        }
                    }
                }
            }
            3 => {
                for &ip in &core_ids {
                    let Some((pb, _, _)) = valid_pie(ip) else {
                        continue;
                    };
                    for &i2 in &core_ids {
                        if i2 == ip {
                            continue;
                        }
                        let Some(&i3) = core_ids.iter().find(|&&x| x != ip && x != i2) else {
                            continue;
                        };
                        if let (Some(hgv), Some((tb, _, _))) = (valid_hg_v(i2), valid_ti(i3))
                            && hgv.1 >= pb.1 + 0.08
                            && hgv.1 <= pb.3 - 0.04
                            && hgv.0 >= pb.0 + 0.16
                            && hgv.2 >= pb.2 + 0.08
                            && tb.1 >= hgv.1 + 0.36
                            && tb.3 >= hgv.3 - 0.14
                        {
                            matches.push(vec![ip, i2, i3]);
                        }
                        if let (Some(hg), Some(fvt)) = (valid_hg(i2), valid_vt(i3))
                            && hg.1 >= pb.1 + 0.08
                            && hg.1 <= pb.3 - 0.04
                            && hg.0 >= pb.0 + 0.16
                            && hg.2 >= pb.2 + 0.08
                            && fvt.1 >= hg.1 + 0.08
                            && fvt.1 <= pb.3 + 0.10
                        {
                            matches.push(vec![ip, i2, i3]);
                        }
                    }
                }
            }
            _ => return None,
        }
        if matches.len() != 1 {
            return None;
        }
        let mut seq = matches.pop()?;
        for &st_id in &stub_ids {
            let sb = &cell[st_id];
            let sx = 0.5 * (sb.left + sb.right);
            let sy = 0.5 * (sb.top + sb.bottom);
            let best_pos = (0..seq.len())
                .min_by(|&a, &b| {
                    let d2 = |pos: usize| {
                        let cb = &cell[seq[pos]];
                        let px = sx.clamp(cb.left, cb.right);
                        let py = sy.clamp(cb.top, cb.bottom);
                        (sx - px).powi(2) + (sy - py).powi(2)
                    };
                    d2(a).total_cmp(&d2(b))
                })
                .unwrap();
            seq.insert(best_pos + 1, st_id);
        }
        let canonical = seq == (0..cell.len()).collect::<Vec<_>>();
        if allow_any_order || canonical {
            Some(stub_ids.len())
        } else {
            None
        }
    };

    type PosExpect = (char, usize, usize, usize);
    type ExpectedCfg<'a> = (&'a str, f32, bool, &'a [PosExpect]);
    let idx_of = |ch: char| targets.iter().position(|&c| c == ch).unwrap();
    let expected: &[ExpectedCfg<'_>] = &[
        (
            "64_def",
            64.0,
            false,
            &[
                ('馆', 0, 4, 0),
                ('蚀', 0, 3, 0),
                ('饥', 0, 4, 0),
                ('饨', 0, 3, 0),
                ('饬', 0, 4, 0),
                ('馂', 0, 6, 1),
            ],
        ),
        (
            "80_def",
            80.0,
            false,
            &[
                ('饮', 0, 5, 1),
                ('馆', 0, 5, 0),
                ('馒', 0, 4, 0),
                ('蚀', 0, 4, 0),
                ('饥', 0, 5, 0),
                ('馔', 0, 5, 1),
                ('馐', 0, 5, 0),
                ('饪', 0, 4, 1),
                ('饴', 0, 5, 0),
                ('馁', 0, 4, 0),
                ('饳', 0, 4, 0),
                ('饻', 0, 4, 0),
                ('馀', 0, 5, 0),
                ('馇', 0, 5, 0),
                ('馉', 0, 4, 0),
                ('馈', 0, 4, 0),
            ],
        ),
        (
            "64_m14",
            64.0,
            true,
            &[
                ('饮', 0, 4, 0),
                ('馆', 0, 4, 0),
                ('饲', 0, 5, 1),
                ('蚀', 0, 4, 0),
                ('饵', 0, 5, 0),
                ('馄', 0, 4, 0),
                ('饨', 0, 4, 0),
                ('馍', 0, 4, 1),
                ('馐', 0, 4, 0),
                ('饪', 0, 3, 0),
                ('饳', 0, 4, 0),
                ('馇', 0, 5, 0),
                ('馉', 0, 4, 0),
                ('馊', 0, 5, 0),
                ('馈', 0, 4, 0),
            ],
        ),
        (
            "80_m14",
            80.0,
            true,
            &[
                ('饮', 0, 4, 0),
                ('饰', 0, 5, 1),
                ('馅', 0, 5, 0),
                ('馋', 0, 4, 0),
                ('馒', 0, 5, 0),
                ('饶', 0, 5, 0),
                ('饥', 0, 5, 0),
                ('饬', 0, 4, 0),
                ('饴', 0, 5, 0),
                ('饫', 0, 5, 0),
                ('馇', 0, 4, 0),
                ('馉', 0, 5, 1),
                ('馊', 0, 4, 0),
                ('馎', 0, 4, 0),
            ],
        ),
    ];

    let negs: Vec<char> = targets[40..].to_vec();
    assert_eq!(negs.len(), 60);
    let mut total_pos = 0usize;
    let mut total_stubs = 0usize;
    for &(label, font_size, margin_14mm, pos_list) in expected {
        let pages = run_pages(text.clone(), font_size, 7, margin_14mm);
        for &(ch, start, end, exp_stubs) in pos_list {
            let st = &pages[idx_of(ch)];
            assert!(
                separable(st, start, end),
                "{ch} ({label}) window {start}..{end} must be endpoint-separable"
            );
            let got_stubs = check_shi_subcell(&st[start..end], false, true).unwrap_or_else(|| {
                panic!("{ch} ({label}) window {start}..{end} did not match canonical Rule 0a-33")
            });
            assert_eq!(got_stubs, exp_stubs, "{ch} ({label}) stub count mismatch");
            total_pos += 1;
            total_stubs += got_stubs;
        }
        for &neg in &negs {
            let st = &pages[idx_of(neg)];
            if (3..=6).contains(&st.len()) {
                assert!(
                    check_shi_subcell(st, true, true).is_none(),
                    "{neg} ({label}) full glyph matched Rule 0a-33"
                );
            }
            for win_len in 3..=6 {
                if win_len > st.len() {
                    continue;
                }
                for start in 0..=(st.len() - win_len) {
                    let end = start + win_len;
                    if !separable(st, start, end) {
                        continue;
                    }
                    assert!(
                        check_shi_subcell(&st[start..end], true, true).is_none(),
                        "{neg} ({label}) separable window {start}..{end} matched Rule 0a-33"
                    );
                }
            }
        }
    }
    assert_eq!(total_pos, 51, "expected 51 canonical Rule 0a-33 subcells");
    assert_eq!(total_stubs, 8, "expected 8 micro-stubs across 51 subcells");
}

#[test]
fn rule_0a34_si_compounds_real_font_order() {
    use handwriting_core::writerstudio::{Compensation, Mode, Options, generate};
    use handwriting_core::{
        Cancellation, FontBook, LayoutStyle, Limits, Parameters, RenderRequest,
    };
    use serde_json::Value;
    use std::path::Path;

    let font_path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/font_assets/霞鹜文楷.ttf");
    let font_bytes = std::fs::read(&font_path).expect("bundled LXGW WenKai font");
    let fonts = FontBook::new(&font_bytes, &[]).expect("load FontBook");

    let run_pages =
        |text: String, font_size: f32, seed: u64, margin_14mm: bool| -> Vec<Vec<Vec<[f64; 2]>>> {
            let params = if margin_14mm {
                let scale = 1036.0f32 / 1000.0;
                Parameters {
                    width: Some(1036),
                    height: Some(420),
                    font_size: font_size * scale,
                    line_spacing: (font_size * 1.9).round() * scale,
                    left_margin: 98.0,
                    right_margin: 98.0,
                    top_margin: 98.0,
                    bottom_margin: 98.0,
                    layout_style: LayoutStyle::Homework,
                    strikethrough_probability: 0.0,
                    seed,
                    preview: false,
                    ..Parameters::default()
                }
            } else {
                Parameters {
                    width: Some(1000),
                    height: Some(405),
                    font_size,
                    line_spacing: (font_size * 1.9).round(),
                    layout_style: LayoutStyle::Homework,
                    strikethrough_probability: 0.0,
                    seed,
                    preview: false,
                    ..Parameters::default()
                }
            };
            let options = Options {
                width_mm: 148.0,
                pen_mm: 0.35,
                compensation: Compensation::Off,
                mode: Mode::Hybrid,
                dot_dab: false,
                page: None,
            };
            let req = RenderRequest {
                text,
                params,
                fonts: fonts.clone(),
                limits: Limits::default(),
                background: None,
                extra_backgrounds: Vec::new(),
            };
            let book = generate(&req, options, &Cancellation::default(), |_| Ok(())).unwrap();
            let mut buf = Vec::new();
            book.write_plotter_json(&mut buf, &Cancellation::default())
                .unwrap();
            let json: Value = serde_json::from_slice(&buf).unwrap();
            json["pages"]
                .as_array()
                .unwrap()
                .iter()
                .map(|pg| {
                    let mut out = Vec::new();
                    for blk in pg["blocks"].as_array().unwrap() {
                        for st in blk["strokes"].as_array().unwrap() {
                            if st["kind"].as_str() == Some("extra") {
                                continue;
                            }
                            let pts: Vec<[f64; 2]> = st["pts"]
                                .as_array()
                                .unwrap()
                                .iter()
                                .map(|p| [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()])
                                .collect();
                            if pts.len() >= 2 {
                                out.push(pts);
                            }
                        }
                    }
                    out
                })
                .collect()
        };

    // Exact 100-char stream shared with compare_corpus_r6.py (POS=40, clean 纟/糸-free NEG=60).
    let pos_si = "红绿线纸组经结给统细编织练终续维级约纪纯纱纲纳纵纷纺纽纾绍绊纠纤纬纭绅绽绕绘缩绝";
    let neg_si = "幼幻兹幽乡么江径劲洁桔吉低底抵浅钱栈祖阻租冬恰拾充流硫佃堆谁难读卖偏篇遍识积冻栋炼钓芳极汲吸记忌炖顿钝钢刚仿访防技枝好如";
    let targets: Vec<char> = pos_si.chars().chain(neg_si.chars()).collect();
    assert_eq!(pos_si.chars().count(), 40);
    assert_eq!(neg_si.chars().count(), 60);
    assert_eq!(targets.len(), 100);
    let text = targets
        .iter()
        .map(char::to_string)
        .collect::<Vec<_>>()
        .join("\n---\n");

    struct GroupEntry {
        left: f64,
        top: f64,
        right: f64,
        bottom: f64,
        idxs: Vec<usize>,
    }

    let uf_batches = |sub: &[Vec<[f64; 2]>]| -> Vec<GroupEntry> {
        let n = sub.len();
        let mut parent: Vec<usize> = (0..n).collect();
        let find = |p: &mut [usize], mut x: usize| -> usize {
            while p[x] != x {
                p[x] = p[p[x]];
                x = p[x];
            }
            x
        };
        let tol2 = 0.205_f64.powi(2);
        for (i, si) in sub.iter().enumerate() {
            let ei = [si[0], *si.last().unwrap()];
            for (j, sj) in sub.iter().enumerate().skip(i + 1) {
                let ej = [sj[0], *sj.last().unwrap()];
                if ei.iter().any(|p| {
                    ej.iter()
                        .any(|q| (p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2) <= tol2)
                }) {
                    let ri = find(&mut parent, i);
                    let rj = find(&mut parent, j);
                    if ri != rj {
                        parent[rj] = ri;
                    }
                }
            }
        }
        let mut group_order: Vec<usize> = Vec::new();
        let mut group_members: Vec<Vec<usize>> = Vec::new();
        for i in 0..n {
            let r = find(&mut parent, i);
            if let Some(pos) = group_order.iter().position(|&x| x == r) {
                group_members[pos].push(i);
            } else {
                group_order.push(r);
                group_members.push(vec![i]);
            }
        }
        group_members
            .into_iter()
            .map(|idxs| {
                let mut left = f64::INFINITY;
                let mut top = f64::INFINITY;
                let mut right = f64::NEG_INFINITY;
                let mut bottom = f64::NEG_INFINITY;
                for &idx in &idxs {
                    for &p in &sub[idx] {
                        left = left.min(p[0]);
                        top = top.min(p[1]);
                        right = right.max(p[0]);
                        bottom = bottom.max(p[1]);
                    }
                }
                GroupEntry {
                    left,
                    top,
                    right,
                    bottom,
                    idxs,
                }
            })
            .collect()
    };

    let separable = |all: &[Vec<[f64; 2]>], start: usize, end: usize| -> bool {
        let tol2 = 0.205_f64.powi(2);
        for si in all.iter().take(end).skip(start) {
            for (j, sj) in all.iter().enumerate() {
                if (start..end).contains(&j) {
                    continue;
                }
                for pa in [si[0], *si.last().unwrap()] {
                    for pb in [sj[0], *sj.last().unwrap()] {
                        if (pa[0] - pb[0]).powi(2) + (pa[1] - pb[1]).powi(2) <= tol2 {
                            return false;
                        }
                    }
                }
            }
        }
        true
    };

    // 1:1 mirror of `try_rule_0a34_si` (JSON coordinates are already Y-down mm).
    let check_si_subcell = |sub: &[Vec<[f64; 2]>],
                            allow_any_order: bool,
                            allow_stub: bool|
     -> Option<usize> {
        type NormBox = (f64, f64, f64, f64);

        let cell = uf_batches(sub);
        if !(3..=6).contains(&cell.len()) {
            return None;
        }
        let c_left = cell.iter().map(|b| b.left).fold(f64::INFINITY, f64::min);
        let c_top = cell.iter().map(|b| b.top).fold(f64::INFINITY, f64::min);
        let c_right = cell
            .iter()
            .map(|b| b.right)
            .fold(f64::NEG_INFINITY, f64::max);
        let c_bottom = cell
            .iter()
            .map(|b| b.bottom)
            .fold(f64::NEG_INFINITY, f64::max);
        let cw = c_right - c_left;
        let ch = c_bottom - c_top;
        if !(c_left.is_finite()
            && c_top.is_finite()
            && c_right.is_finite()
            && c_bottom.is_finite()
            && cw.is_finite()
            && ch.is_finite()
            && cw >= 1.20
            && ch >= 2.20
            && ch >= 1.35 * cw
            && ch <= 4.20 * cw)
        {
            return None;
        }
        let mut stub_ids = Vec::new();
        let mut core_ids = Vec::new();
        for (i, b) in cell.iter().enumerate() {
            if (b.right - b.left) <= 0.12 * cw && (b.bottom - b.top) <= 0.06 * ch {
                stub_ids.push(i);
            } else {
                core_ids.push(i);
            }
        }
        if (!allow_stub && !stub_ids.is_empty())
            || stub_ids.len() > 1
            || !(3..=5).contains(&core_ids.len())
        {
            return None;
        }
        if !stub_ids.iter().all(|&st| {
            let sb = &cell[st];
            core_ids.iter().any(|&ci| {
                let cb = &cell[ci];
                sb.left <= cb.right + 0.10 * cw
                    && sb.right >= cb.left - 0.10 * cw
                    && sb.top <= cb.bottom + 0.09 * ch
                    && sb.bottom >= cb.top - 0.09 * ch
            })
        }) {
            return None;
        }

        let nbox = |i: usize| -> NormBox {
            let b = &cell[i];
            (
                (b.left - c_left) / cw,
                (b.top - c_top) / ch,
                (b.right - c_left) / cw,
                (b.bottom - c_top) / ch,
            )
        };
        let is_finite_box =
            |b: NormBox| b.0.is_finite() && b.1.is_finite() && b.2.is_finite() && b.3.is_finite();
        let nends = |i: usize| -> Option<([f64; 2], [f64; 2])> {
            let p0 = sub[*cell[i].idxs.first()?][0];
            let p1 = *sub[*cell[i].idxs.last()?].last()?;
            let n0 = [(p0[0] - c_left) / cw, (p0[1] - c_top) / ch];
            let n1 = [(p1[0] - c_left) / cw, (p1[1] - c_top) / ch];
            if n0[0].is_finite() && n0[1].is_finite() && n1[0].is_finite() && n1[1].is_finite() {
                Some((n0, n1))
            } else {
                None
            }
        };

        let valid_pie = |i: usize,
                         y_min: f64,
                         y_max_t: f64,
                         y_min_b: f64,
                         y_max_b: f64|
         -> Option<(NormBox, [f64; 2], [f64; 2])> {
            let nb = nbox(i);
            let (p0, p1) = nends(i)?;
            let bw = nb.2 - nb.0;
            let bh = nb.3 - nb.1;
            let (t, bot) = if p0[1] <= p1[1] { (p0, p1) } else { (p1, p0) };
            if is_finite_box(nb)
                && nb.1 >= y_min
                && nb.1 <= y_max_t
                && nb.3 >= y_min_b
                && nb.3 <= y_max_b
                && nb.0 <= 0.56
                && bw >= 0.16
                && bh >= 0.22
                && t[0] >= bot[0] + 0.12
                && bot[1] >= t[1] + 0.20
                && t[1] <= nb.1 + 0.10
                && bot[1] >= nb.3 - 0.10
            {
                Some((nb, t, bot))
            } else {
                None
            }
        };
        let valid_h1 = |i: usize| -> Option<(NormBox, [f64; 2], [f64; 2])> {
            let nb = nbox(i);
            let (p0, p1) = nends(i)?;
            let bw = nb.2 - nb.0;
            let bh = nb.3 - nb.1;
            let (lpt, rpt) = if p0[0] <= p1[0] { (p0, p1) } else { (p1, p0) };
            if is_finite_box(nb)
                && (0.20..=0.48).contains(&nb.1)
                && (0.30..=0.60).contains(&nb.3)
                && nb.0 <= 0.38
                && nb.2 <= 0.84
                && bw >= 0.20
                && bh <= 0.24
                && rpt[0] >= lpt[0] + 0.18
                && rpt[1] >= lpt[1] + 0.02
                && (rpt[1] - lpt[1]) <= 1.10 * (rpt[0] - lpt[0])
            {
                Some((nb, lpt, rpt))
            } else {
                None
            }
        };
        let valid_h2 = |i: usize| -> Option<(NormBox, [f64; 2], [f64; 2])> {
            let nb = nbox(i);
            let (p0, p1) = nends(i)?;
            let bw = nb.2 - nb.0;
            let bh = nb.3 - nb.1;
            let (lpt, rpt) = if p0[0] <= p1[0] { (p0, p1) } else { (p1, p0) };
            if is_finite_box(nb)
                && (0.46..=0.80).contains(&nb.1)
                && (0.50..=0.86).contains(&nb.3)
                && nb.0 <= 0.56
                && nb.2 >= 0.44
                && bw >= 0.24
                && bh <= 0.20
                && rpt[0] >= lpt[0] + 0.22
                && (rpt[1] - lpt[1]).abs() <= 0.48 * (rpt[0] - lpt[0])
                && rpt[1] <= lpt[1] + 0.06
            {
                Some((nb, lpt, rpt))
            } else {
                None
            }
        };
        let valid_ti = |i: usize| -> Option<(NormBox, [f64; 2], [f64; 2])> {
            let nb = nbox(i);
            let (p0, p1) = nends(i)?;
            let bw = nb.2 - nb.0;
            let bh = nb.3 - nb.1;
            let (lpt, rpt) = if p0[0] <= p1[0] { (p0, p1) } else { (p1, p0) };
            if is_finite_box(nb)
                && nb.0 <= 0.42
                && nb.2 >= 0.62
                && nb.1 >= 0.60
                && nb.3 >= 0.88
                && bw >= 0.28
                && (0.05..=0.36).contains(&bh)
                && rpt[0] >= lpt[0] + 0.26
                && lpt[1] >= rpt[1] + 0.05
                && (lpt[1] - rpt[1]) <= 0.92 * (rpt[0] - lpt[0])
            {
                Some((nb, lpt, rpt))
            } else {
                None
            }
        };
        let valid_ph =
            |i: usize, y_min: f64, y_max_t: f64, y_min_b: f64, y_max_b: f64| -> Option<NormBox> {
                let nb = nbox(i);
                let bw = nb.2 - nb.0;
                let bh = nb.3 - nb.1;
                if !(is_finite_box(nb)
                    && nb.1 >= y_min
                    && nb.1 <= y_max_t
                    && nb.3 >= y_min_b
                    && nb.3 <= y_max_b
                    && nb.0 <= 0.38
                    && bw >= 0.20
                    && bh >= 0.24)
                {
                    return None;
                }
                let mut has_ur = false;
                let mut has_ll = false;
                let mut has_lr = false;
                for &si in &cell[i].idxs {
                    for p in &sub[si] {
                        let nx = (p[0] - c_left) / cw;
                        let ny = (p[1] - c_top) / ch;
                        if !(nx.is_finite() && ny.is_finite()) {
                            return None;
                        }
                        if nx >= nb.0 + 0.45 * bw && ny <= nb.1 + 0.22 * bh {
                            has_ur = true;
                        }
                        if nx <= nb.0 + 0.22 * bw && ny >= nb.1 + 0.45 * bh {
                            has_ll = true;
                        }
                        if nx >= nb.0 + 0.50 * bw && ny >= nb.1 + 0.60 * bh {
                            has_lr = true;
                        }
                    }
                }
                let (p0, p1) = nends(i)?;
                let (t_end, b_end) = if p0[1] <= p1[1] { (p0, p1) } else { (p1, p0) };
                if has_ur
                    && has_ll
                    && has_lr
                    && t_end[0] >= nb.0 + 0.30 * bw
                    && b_end[0] >= nb.0 + 0.30 * bw
                    && b_end[1] >= t_end[1] + 0.20
                {
                    Some(nb)
                } else {
                    None
                }
            };

        let mut matches: Vec<Vec<usize>> = Vec::new();
        match core_ids.len() {
            5 => {
                for &iti in &core_ids {
                    let Some((tb, _, _)) = valid_ti(iti) else {
                        continue;
                    };
                    for &ih2 in &core_ids {
                        if ih2 == iti {
                            continue;
                        }
                        let Some((h2b, _, _)) = valid_h2(ih2) else {
                            continue;
                        };
                        if !(tb.1 >= h2b.1 + 0.04 && tb.3 >= h2b.3 + 0.08) {
                            continue;
                        }
                        for &ih1 in &core_ids {
                            if ih1 == iti || ih1 == ih2 {
                                continue;
                            }
                            let Some((h1b, h1l, _)) = valid_h1(ih1) else {
                                continue;
                            };
                            let mut rem_it = core_ids
                                .iter()
                                .copied()
                                .filter(|&x| x != iti && x != ih2 && x != ih1);
                            let (Some(ra), Some(rb), None) =
                                (rem_it.next(), rem_it.next(), rem_it.next())
                            else {
                                continue;
                            };
                            for (ip1, ip2) in [(ra, rb), (rb, ra)] {
                                if let (Some((p1b, _, p1bot)), Some((p2b, _, _))) = (
                                    valid_pie(ip1, 0.0, 0.14, 0.24, 0.48),
                                    valid_pie(ip2, 0.08, 0.40, 0.50, 0.85),
                                ) && h2b.1 >= h1b.3 + 0.01
                                    && p2b.1 >= p1b.1 + 0.06
                                    && p1b.3 >= h1b.1 - 0.06
                                    && p1b.3 <= h1b.3 + 0.04
                                    && (p1bot[0] - h1l[0]).abs() <= 0.24
                                    && p2b.3 >= h2b.1 - 0.06
                                    && p2b.3 <= h2b.3 + 0.10
                                {
                                    matches.push(vec![ip1, ih1, ip2, ih2, iti]);
                                }
                            }
                        }
                    }
                }
            }
            4 => {
                for &iti in &core_ids {
                    let Some((tb, _, _)) = valid_ti(iti) else {
                        continue;
                    };
                    for &ih2 in &core_ids {
                        if ih2 == iti {
                            continue;
                        }
                        let Some((h2b, _, _)) = valid_h2(ih2) else {
                            continue;
                        };
                        if !(tb.1 >= h2b.1 + 0.04 && tb.3 >= h2b.3 + 0.08) {
                            continue;
                        }
                        let mut rem_it = core_ids.iter().copied().filter(|&x| x != iti && x != ih2);
                        let (Some(ra), Some(rb), None) =
                            (rem_it.next(), rem_it.next(), rem_it.next())
                        else {
                            continue;
                        };
                        for (iph1, ip2) in [(ra, rb), (rb, ra)] {
                            if let (Some(ph1b), Some((p2b, _, _))) = (
                                valid_ph(iph1, 0.0, 0.14, 0.30, 0.60),
                                valid_pie(ip2, 0.08, 0.42, 0.50, 0.85),
                            ) && h2b.1 >= ph1b.3 - 0.06
                                && p2b.1 >= ph1b.1 + 0.06
                                && p2b.3 >= h2b.1 - 0.06
                                && p2b.3 <= h2b.3 + 0.10
                            {
                                matches.push(vec![iph1, ip2, ih2, iti]);
                            }
                        }
                    }
                    for &ih1 in &core_ids {
                        if ih1 == iti {
                            continue;
                        }
                        let Some((h1b, h1l, _)) = valid_h1(ih1) else {
                            continue;
                        };
                        let mut rem_it = core_ids.iter().copied().filter(|&x| x != iti && x != ih1);
                        let (Some(ra), Some(rb), None) =
                            (rem_it.next(), rem_it.next(), rem_it.next())
                        else {
                            continue;
                        };
                        for (ip1, iph2) in [(ra, rb), (rb, ra)] {
                            if let (Some((p1b, _, p1bot)), Some(ph2b)) = (
                                valid_pie(ip1, 0.0, 0.14, 0.24, 0.48),
                                valid_ph(iph2, 0.08, 0.42, 0.50, 0.86),
                            ) && ph2b.1 >= p1b.1 + 0.06
                                && ph2b.3 >= h1b.3 + 0.10
                                && p1b.3 >= h1b.1 - 0.06
                                && p1b.3 <= h1b.3 + 0.04
                                && (p1bot[0] - h1l[0]).abs() <= 0.24
                                && tb.1 >= ph2b.1 + 0.28
                                && tb.3 >= ph2b.3 + 0.06
                            {
                                matches.push(vec![ip1, ih1, iph2, iti]);
                            }
                        }
                    }
                }
            }
            3 => {
                for &iti in &core_ids {
                    let Some((tb, _, _)) = valid_ti(iti) else {
                        continue;
                    };
                    let mut rem_it = core_ids.iter().copied().filter(|&x| x != iti);
                    let (Some(ra), Some(rb), None) = (rem_it.next(), rem_it.next(), rem_it.next())
                    else {
                        continue;
                    };
                    for (iph1, iph2) in [(ra, rb), (rb, ra)] {
                        if let (Some(ph1b), Some(ph2b)) = (
                            valid_ph(iph1, 0.0, 0.14, 0.30, 0.60),
                            valid_ph(iph2, 0.08, 0.44, 0.50, 0.86),
                        ) && ph2b.1 >= ph1b.1 + 0.10
                            && ph2b.3 >= ph1b.3 + 0.14
                            && tb.1 >= ph2b.1 + 0.28
                            && tb.3 >= ph2b.3 + 0.06
                        {
                            matches.push(vec![iph1, iph2, iti]);
                        }
                    }
                }
            }
            _ => return None,
        }
        if matches.len() != 1 {
            return None;
        }
        let mut seq = matches.pop()?;
        for &st_id in &stub_ids {
            let sb = &cell[st_id];
            let sx = 0.5 * (sb.left + sb.right);
            let sy = 0.5 * (sb.top + sb.bottom);
            let best_pos = (0..seq.len())
                .min_by(|&a, &b| {
                    let d2 = |pos: usize| {
                        let cb = &cell[seq[pos]];
                        let px = sx.clamp(cb.left, cb.right);
                        let py = sy.clamp(cb.top, cb.bottom);
                        (sx - px).powi(2) + (sy - py).powi(2)
                    };
                    d2(a).total_cmp(&d2(b))
                })
                .unwrap();
            seq.insert(best_pos + 1, st_id);
        }
        let canonical = seq == (0..cell.len()).collect::<Vec<_>>();
        if allow_any_order || canonical {
            Some(stub_ids.len())
        } else {
            None
        }
    };

    type PosExpect = (char, usize, usize, usize);
    type ExpectedCfg<'a> = (&'a str, f32, bool, &'a [PosExpect]);
    let idx_of = |ch: char| targets.iter().position(|&c| c == ch).unwrap();
    let expected: &[ExpectedCfg<'_>] = &[
        (
            "64_def",
            64.0,
            false,
            &[
                ('红', 0, 5, 0),
                ('绿', 0, 6, 1),
                ('线', 0, 5, 0),
                ('纸', 0, 5, 0),
                ('组', 0, 5, 0),
                ('经', 0, 5, 0),
                ('给', 0, 5, 0),
                ('统', 0, 5, 0),
                ('细', 0, 5, 0),
                ('织', 0, 5, 0),
                ('练', 0, 5, 0),
                ('续', 0, 6, 1),
                ('约', 0, 6, 1),
                ('纪', 0, 5, 0),
                ('纱', 0, 4, 0),
                ('纲', 0, 5, 0),
                ('纳', 0, 5, 0),
                ('纺', 0, 5, 0),
                ('纾', 0, 5, 0),
                ('绊', 0, 4, 0),
                ('纤', 0, 4, 0),
                ('纬', 0, 5, 0),
                ('纭', 0, 4, 0),
                ('绕', 0, 4, 0),
            ],
        ),
        (
            "80_def",
            80.0,
            false,
            &[
                ('红', 0, 5, 0),
                ('绿', 0, 5, 0),
                ('线', 0, 6, 1),
                ('纸', 0, 6, 1),
                ('组', 0, 5, 0),
                ('经', 0, 5, 0),
                ('给', 0, 5, 0),
                ('统', 0, 5, 0),
                ('细', 0, 5, 0),
                ('终', 0, 5, 0),
                ('维', 0, 5, 0),
                ('级', 0, 5, 0),
                ('纪', 0, 5, 0),
                ('纯', 0, 5, 0),
                ('纲', 0, 5, 0),
                ('纳', 0, 5, 1),
                ('纷', 0, 5, 0),
                ('纽', 0, 5, 0),
                ('纾', 0, 5, 0),
                ('绊', 0, 5, 0),
                ('纠', 0, 5, 0),
                ('纤', 0, 5, 0),
                ('纬', 0, 5, 0),
                ('绅', 0, 5, 0),
                ('绘', 0, 5, 0),
            ],
        ),
        (
            "64_m14",
            64.0,
            true,
            &[
                ('统', 0, 5, 0),
                ('细', 0, 5, 0),
                ('编', 0, 4, 0),
                ('织', 0, 5, 0),
                ('练', 0, 6, 1),
                ('终', 0, 5, 0),
                ('纯', 0, 5, 0),
                ('纱', 0, 5, 0),
                ('纲', 0, 5, 0),
                ('纳', 0, 5, 0),
                ('纺', 0, 5, 0),
                ('纾', 0, 5, 0),
                ('绍', 0, 5, 0),
                ('纤', 0, 5, 0),
                ('纬', 0, 5, 0),
                ('绅', 0, 5, 0),
                ('绽', 0, 5, 0),
                ('绕', 0, 5, 0),
                ('绘', 0, 5, 0),
                ('绝', 0, 5, 0),
            ],
        ),
        (
            "80_m14",
            80.0,
            true,
            &[
                ('红', 0, 5, 0),
                ('绿', 0, 5, 0),
                ('线', 0, 5, 0),
                ('纸', 0, 5, 0),
                ('经', 0, 5, 0),
                ('统', 0, 5, 0),
                ('细', 0, 5, 0),
                ('编', 0, 6, 1),
                ('维', 0, 5, 0),
                ('级', 0, 5, 0),
                ('纪', 0, 5, 0),
                ('纯', 0, 5, 0),
                ('纲', 0, 5, 0),
                ('纳', 0, 5, 0),
                ('纷', 0, 5, 0),
                ('纺', 0, 6, 0),
                ('纾', 0, 5, 1),
                ('纠', 0, 5, 0),
                ('纤', 0, 5, 0),
                ('纭', 0, 5, 0),
                ('绘', 0, 5, 0),
                ('缩', 0, 5, 0),
            ],
        ),
    ];

    let negs: Vec<char> = targets[40..].to_vec();
    assert_eq!(negs.len(), 60);
    let mut total_pos = 0usize;
    let mut total_stubs = 0usize;
    for &(label, font_size, margin_14mm, pos_list) in expected {
        let pages = run_pages(text.clone(), font_size, 7, margin_14mm);
        for &(ch, start, end, exp_stubs) in pos_list {
            let st = &pages[idx_of(ch)];
            assert!(
                separable(st, start, end),
                "{ch} ({label}) window {start}..{end} must be endpoint-separable"
            );
            let got_stubs = check_si_subcell(&st[start..end], false, true).unwrap_or_else(|| {
                panic!("{ch} ({label}) window {start}..{end} did not match canonical Rule 0a-34")
            });
            assert_eq!(got_stubs, exp_stubs, "{ch} ({label}) stub count mismatch");
            total_pos += 1;
            total_stubs += got_stubs;
        }
        for &neg in &negs {
            let st = &pages[idx_of(neg)];
            if (3..=6).contains(&st.len()) {
                assert!(
                    check_si_subcell(st, true, true).is_none(),
                    "{neg} ({label}) full glyph matched Rule 0a-34"
                );
            }
            for win_len in 3..=6 {
                if win_len > st.len() {
                    continue;
                }
                for start in 0..=(st.len() - win_len) {
                    let end = start + win_len;
                    if !separable(st, start, end) {
                        continue;
                    }
                    assert!(
                        check_si_subcell(&st[start..end], true, true).is_none(),
                        "{neg} ({label}) separable window {start}..{end} matched Rule 0a-34"
                    );
                }
            }
        }
    }
    assert_eq!(total_pos, 91, "expected 91 canonical Rule 0a-34 subcells");
    assert_eq!(total_stubs, 9, "expected 9 micro-stubs across 91 subcells");
}

#[test]
fn rule_0a35_xin_compounds_real_font_order() {
    use handwriting_core::writerstudio::{Compensation, Mode, Options, generate};
    use handwriting_core::{
        Cancellation, FontBook, LayoutStyle, Limits, Parameters, RenderRequest,
    };
    use serde_json::Value;
    use std::path::Path;

    let font_path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/font_assets/霞鹜文楷.ttf");
    let font_bytes = std::fs::read(&font_path).expect("bundled LXGW WenKai font");
    let fonts = FontBook::new(&font_bytes, &[]).expect("load FontBook");

    let run_pages =
        |text: String, font_size: f32, seed: u64, margin_14mm: bool| -> Vec<Vec<Vec<[f64; 2]>>> {
            let params = if margin_14mm {
                let scale = 1036.0f32 / 1000.0;
                Parameters {
                    width: Some(1036),
                    height: Some(420),
                    font_size: font_size * scale,
                    line_spacing: (font_size * 1.9).round() * scale,
                    left_margin: 98.0,
                    right_margin: 98.0,
                    top_margin: 98.0,
                    bottom_margin: 98.0,
                    layout_style: LayoutStyle::Homework,
                    strikethrough_probability: 0.0,
                    seed,
                    preview: false,
                    ..Parameters::default()
                }
            } else {
                Parameters {
                    width: Some(1000),
                    height: Some(405),
                    font_size,
                    line_spacing: (font_size * 1.9).round(),
                    layout_style: LayoutStyle::Homework,
                    strikethrough_probability: 0.0,
                    seed,
                    preview: false,
                    ..Parameters::default()
                }
            };
            let options = Options {
                width_mm: 148.0,
                pen_mm: 0.35,
                compensation: Compensation::Off,
                mode: Mode::Hybrid,
                dot_dab: false,
                page: None,
            };
            let req = RenderRequest {
                text,
                params,
                fonts: fonts.clone(),
                limits: Limits::default(),
                background: None,
                extra_backgrounds: Vec::new(),
            };
            let book = generate(&req, options, &Cancellation::default(), |_| Ok(())).unwrap();
            let mut buf = Vec::new();
            book.write_plotter_json(&mut buf, &Cancellation::default())
                .unwrap();
            let json: Value = serde_json::from_slice(&buf).unwrap();
            json["pages"]
                .as_array()
                .unwrap()
                .iter()
                .map(|pg| {
                    let mut out = Vec::new();
                    for blk in pg["blocks"].as_array().unwrap() {
                        for st in blk["strokes"].as_array().unwrap() {
                            if st["kind"].as_str() == Some("extra") {
                                continue;
                            }
                            let pts: Vec<[f64; 2]> = st["pts"]
                                .as_array()
                                .unwrap()
                                .iter()
                                .map(|p| [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()])
                                .collect();
                            if pts.len() >= 2 {
                                out.push(pts);
                            }
                        }
                    }
                    out
                })
                .collect()
        };

    // Exact 100-char stream shared with compare_corpus_r7.py (POS=40, clean 忄/心-free NEG=60).
    let pos_xin =
        "快慢忙怕怪惊惜情怀怜恨悔恼悦悟恰悄惯惭慨慌慎懂懒忆性恒恢恍怯怔怵惕惘惦惧惨惮憬憾";
    let neg_xin = "小少水办尖尘尚尝党光肖削哨消梢江河法活注流清深池汗汁汉汇波测行往征待很律得仁他你们住位低体何作使保信川州卜外处补火木禾秋";
    let targets: Vec<char> = pos_xin.chars().chain(neg_xin.chars()).collect();
    assert_eq!(pos_xin.chars().count(), 40);
    assert_eq!(neg_xin.chars().count(), 60);
    assert_eq!(targets.len(), 100);
    let text = targets
        .iter()
        .map(char::to_string)
        .collect::<Vec<_>>()
        .join("\n---\n");

    #[derive(Clone)]
    struct GroupEntry {
        left: f64,
        top: f64,
        right: f64,
        bottom: f64,
        idxs: Vec<usize>,
    }

    let uf_batches = |sub: &[Vec<[f64; 2]>]| -> Vec<GroupEntry> {
        let n = sub.len();
        let mut parent: Vec<usize> = (0..n).collect();
        let find = |p: &mut [usize], mut x: usize| -> usize {
            while p[x] != x {
                p[x] = p[p[x]];
                x = p[x];
            }
            x
        };
        let tol2 = 0.205_f64.powi(2);
        for (i, si) in sub.iter().enumerate() {
            let ei = [si[0], *si.last().unwrap()];
            for (j, sj) in sub.iter().enumerate().skip(i + 1) {
                let ej = [sj[0], *sj.last().unwrap()];
                if ei.iter().any(|p| {
                    ej.iter()
                        .any(|q| (p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2) <= tol2)
                }) {
                    let ri = find(&mut parent, i);
                    let rj = find(&mut parent, j);
                    if ri != rj {
                        parent[rj] = ri;
                    }
                }
            }
        }
        let mut group_order: Vec<usize> = Vec::new();
        let mut group_members: Vec<Vec<usize>> = Vec::new();
        for i in 0..n {
            let r = find(&mut parent, i);
            if let Some(pos) = group_order.iter().position(|&x| x == r) {
                group_members[pos].push(i);
            } else {
                group_order.push(r);
                group_members.push(vec![i]);
            }
        }
        group_members
            .into_iter()
            .map(|idxs| {
                let mut left = f64::INFINITY;
                let mut top = f64::INFINITY;
                let mut right = f64::NEG_INFINITY;
                let mut bottom = f64::NEG_INFINITY;
                for &idx in &idxs {
                    for &p in &sub[idx] {
                        left = left.min(p[0]);
                        top = top.min(p[1]);
                        right = right.max(p[0]);
                        bottom = bottom.max(p[1]);
                    }
                }
                GroupEntry {
                    left,
                    top,
                    right,
                    bottom,
                    idxs,
                }
            })
            .collect()
    };

    let separable = |all: &[Vec<[f64; 2]>], start: usize, end: usize| -> bool {
        let tol2 = 0.205_f64.powi(2);
        for si in all.iter().take(end).skip(start) {
            for (j, sj) in all.iter().enumerate() {
                if (start..end).contains(&j) {
                    continue;
                }
                for pa in [si[0], *si.last().unwrap()] {
                    for pb in [sj[0], *sj.last().unwrap()] {
                        if (pa[0] - pb[0]).powi(2) + (pa[1] - pb[1]).powi(2) <= tol2 {
                            return false;
                        }
                    }
                }
            }
        }
        true
    };

    // 1:1 mirror of `try_rule_0a35_xin` (JSON coordinates are already Y-down mm).
    let check_xin_batches = |cell: &[GroupEntry],
                             sub: &[Vec<[f64; 2]>],
                             allow_any_order: bool,
                             allow_stub: bool|
     -> Option<usize> {
        type NormBox = (f64, f64, f64, f64);

        if !(2..=5).contains(&cell.len()) {
            return None;
        }
        let c_left = cell.iter().map(|b| b.left).fold(f64::INFINITY, f64::min);
        let c_top = cell.iter().map(|b| b.top).fold(f64::INFINITY, f64::min);
        let c_right = cell
            .iter()
            .map(|b| b.right)
            .fold(f64::NEG_INFINITY, f64::max);
        let c_bottom = cell
            .iter()
            .map(|b| b.bottom)
            .fold(f64::NEG_INFINITY, f64::max);
        let cw = c_right - c_left;
        let ch = c_bottom - c_top;
        if !(c_left.is_finite()
            && c_top.is_finite()
            && c_right.is_finite()
            && c_bottom.is_finite()
            && cw.is_finite()
            && ch.is_finite()
            && cw >= 1.05
            && ch >= 4.80
            && ch >= 1.85 * cw
            && ch <= 7.20 * cw)
        {
            return None;
        }
        let mut stub_ids = Vec::new();
        let mut core_ids = Vec::new();
        for (i, b) in cell.iter().enumerate() {
            if (b.right - b.left) <= 0.14 * cw && (b.bottom - b.top) <= 0.05 * ch {
                stub_ids.push(i);
            } else {
                core_ids.push(i);
            }
        }
        if (!allow_stub && !stub_ids.is_empty())
            || stub_ids.len() > 1
            || !(2..=4).contains(&core_ids.len())
        {
            return None;
        }
        if !stub_ids.iter().all(|&st| {
            let sb = &cell[st];
            core_ids.iter().any(|&ci| {
                let cb = &cell[ci];
                sb.left <= cb.right + 0.10 * cw
                    && sb.right >= cb.left - 0.10 * cw
                    && sb.top <= cb.bottom + 0.08 * ch
                    && sb.bottom >= cb.top - 0.08 * ch
            })
        }) {
            return None;
        }

        let nbox = |i: usize| -> NormBox {
            let b = &cell[i];
            (
                (b.left - c_left) / cw,
                (b.top - c_top) / ch,
                (b.right - c_left) / cw,
                (b.bottom - c_top) / ch,
            )
        };
        let is_finite_box =
            |b: NormBox| b.0.is_finite() && b.1.is_finite() && b.2.is_finite() && b.3.is_finite();
        let collect_pts = |i: usize| -> Option<Vec<[f64; 2]>> {
            let mut pts = Vec::new();
            for &si in &cell[i].idxs {
                for &p in &sub[si] {
                    if !(p[0].is_finite() && p[1].is_finite()) {
                        return None;
                    }
                    pts.push(p);
                }
            }
            if pts.is_empty() { None } else { Some(pts) }
        };

        let valid_ldot = |i: usize| -> Option<NormBox> {
            let nb = nbox(i);
            let bw = nb.2 - nb.0;
            let bh = nb.3 - nb.1;
            let w_mm = bw * cw;
            let h_mm = bh * ch;
            if is_finite_box(nb)
                && nb.0 <= 0.08
                && nb.2 <= 0.38
                && (0.06..=0.54).contains(&nb.1)
                && (0.24..=0.72).contains(&nb.3)
                && (0.025..=0.44).contains(&bh)
                && w_mm <= 1.35
                && (h_mm >= 0.85 * w_mm || bh <= 0.08)
            {
                Some(nb)
            } else {
                None
            }
        };
        let valid_rdot = |i: usize| -> Option<NormBox> {
            let nb = nbox(i);
            let bw = nb.2 - nb.0;
            let bh = nb.3 - nb.1;
            if is_finite_box(nb)
                && nb.0 >= 0.44
                && nb.2 >= 0.78
                && (0.06..=0.48).contains(&nb.1)
                && (0.16..=0.56).contains(&nb.3)
                && (0.025..=0.32).contains(&bh)
                && bw >= 0.04
            {
                Some(nb)
            } else {
                None
            }
        };
        let valid_stem = |i: usize| -> Option<NormBox> {
            let nb = nbox(i);
            let bw = nb.2 - nb.0;
            let bh = nb.3 - nb.1;
            if !(is_finite_box(nb)
                && nb.1 <= 0.06
                && nb.3 >= 0.94
                && bh >= 0.88
                && (0.10..=0.86).contains(&nb.0)
                && bw * cw <= 1.65)
            {
                return None;
            }
            let pts = collect_pts(i)?;
            let mut top_sum = 0.0_f64;
            let mut top_cnt = 0usize;
            let mut bot_min = f64::INFINITY;
            let mut bot_max = f64::NEG_INFINITY;
            for p in pts {
                let ny = (p[1] - c_top) / ch;
                if ny <= 0.25 {
                    top_sum += p[0];
                    top_cnt += 1;
                }
                if ny >= 0.82 {
                    bot_min = bot_min.min(p[0]);
                    bot_max = bot_max.max(p[0]);
                }
            }
            if top_cnt == 0 || !bot_min.is_finite() || !bot_max.is_finite() {
                return None;
            }
            let tx = top_sum / top_cnt as f64;
            if tx.is_finite() && bot_min >= tx - 0.11 * ch && bot_max <= tx + 0.13 * ch {
                Some(nb)
            } else {
                None
            }
        };
        let valid_fused_stem_rdot = |i: usize| -> Option<NormBox> {
            let nb = nbox(i);
            let bw = nb.2 - nb.0;
            let bh = nb.3 - nb.1;
            if !(is_finite_box(nb)
                && cw >= 1.55
                && nb.1 <= 0.06
                && nb.3 >= 0.94
                && bh >= 0.88
                && nb.0 >= 0.18
                && nb.2 >= 0.88
                && bw >= 0.42)
            {
                return None;
            }
            let pts = collect_pts(i)?;
            let mut top_max = f64::NEG_INFINITY;
            let mut mid_max = f64::NEG_INFINITY;
            let mut bot_min = f64::INFINITY;
            let mut bot_max = f64::NEG_INFINITY;
            for p in pts {
                let nx = (p[0] - c_left) / cw;
                let ny = (p[1] - c_top) / ch;
                if ny <= 0.14 {
                    top_max = top_max.max(nx);
                }
                if (0.16..=0.54).contains(&ny) {
                    mid_max = mid_max.max(nx);
                }
                if ny >= 0.68 {
                    bot_min = bot_min.min(nx);
                    bot_max = bot_max.max(nx);
                }
            }
            if !(top_max.is_finite()
                && mid_max.is_finite()
                && bot_min.is_finite()
                && bot_max.is_finite())
            {
                return None;
            }
            let stem_r = top_max.max(bot_max);
            if mid_max >= 0.88
                && mid_max >= stem_r + 0.20
                && (mid_max - stem_r) * cw >= 0.65
                && (bot_max - bot_min) * cw <= 1.25
            {
                Some(nb)
            } else {
                None
            }
        };
        let has_upper_right_bulge = |i: usize| -> bool {
            let Some(pts) = collect_pts(i) else {
                return false;
            };
            let mut top_max = f64::NEG_INFINITY;
            let mut mid_max = f64::NEG_INFINITY;
            for p in pts {
                let nx = (p[0] - c_left) / cw;
                let ny = (p[1] - c_top) / ch;
                if ny <= 0.14 {
                    top_max = top_max.max(nx);
                }
                if (0.16..=0.54).contains(&ny) {
                    mid_max = mid_max.max(nx);
                }
            }
            top_max.is_finite()
                && mid_max.is_finite()
                && mid_max >= top_max + 0.16
                && (mid_max - top_max) * cw >= 0.45
        };

        let mut matches: Vec<Vec<usize>> = Vec::new();
        match core_ids.len() {
            2 => {
                for &il in &core_ids {
                    let Some(lb) = valid_ldot(il) else {
                        continue;
                    };
                    for &isr in &core_ids {
                        if isr == il {
                            continue;
                        }
                        let Some(srb) = valid_fused_stem_rdot(isr) else {
                            continue;
                        };
                        if srb.0 >= lb.0 + 0.10 && lb.2 <= srb.0 + 0.16 {
                            matches.push(vec![il, isr]);
                        }
                    }
                }
            }
            3 => {
                for &il in &core_ids {
                    let Some(lb) = valid_ldot(il) else {
                        continue;
                    };
                    for &ir in &core_ids {
                        if ir == il {
                            continue;
                        }
                        let Some(rb) = valid_rdot(ir) else {
                            continue;
                        };
                        for &ist in &core_ids {
                            if ist == il || ist == ir {
                                continue;
                            }
                            let Some(sb) = valid_stem(ist) else {
                                continue;
                            };
                            if lb.2 <= sb.2 + 0.06
                                && sb.0 >= lb.0 + 0.06
                                && rb.0 >= sb.0 + 0.05
                                && rb.2 >= sb.2 + 0.06
                                && lb.3 >= rb.1 - 0.06
                            {
                                matches.push(vec![il, ir, ist]);
                            }
                        }
                    }
                }
                for &il in &core_ids {
                    let Some(lb) = valid_ldot(il) else {
                        continue;
                    };
                    for &iup in &core_ids {
                        if iup == il {
                            continue;
                        }
                        let ub = nbox(iup);
                        if !(is_finite_box(ub)
                            && ub.1 <= 0.06
                            && (0.28..=0.56).contains(&ub.3)
                            && ub.0 >= lb.0 + 0.08
                            && ub.2 >= 0.86
                            && (ub.2 - ub.0) >= 0.36
                            && has_upper_right_bulge(iup))
                        {
                            continue;
                        }
                        for &ilo in &core_ids {
                            if ilo == il || ilo == iup {
                                continue;
                            }
                            let lob = nbox(ilo);
                            if is_finite_box(lob)
                                && lob.1 >= 0.20
                                && lob.1 <= ub.3 + 0.06
                                && lob.3 >= 0.94
                                && (lob.2 - lob.0) * cw <= 1.40
                                && lob.0 >= lb.0 + 0.08
                                && lob.2 <= ub.2 - 0.10
                            {
                                matches.push(vec![il, iup, ilo]);
                            }
                        }
                    }
                }
            }
            4 => {
                for &il in &core_ids {
                    let Some(lb) = valid_ldot(il) else {
                        continue;
                    };
                    for &ir in &core_ids {
                        if ir == il {
                            continue;
                        }
                        let Some(rb) = valid_rdot(ir) else {
                            continue;
                        };
                        for &iup in &core_ids {
                            if iup == il || iup == ir {
                                continue;
                            }
                            let ub = nbox(iup);
                            if !(is_finite_box(ub)
                                && ub.1 <= 0.06
                                && (0.26..=0.62).contains(&ub.3)
                                && (ub.2 - ub.0) * cw <= 1.45
                                && ub.0 >= lb.0 + 0.06)
                            {
                                continue;
                            }
                            for &ilo in &core_ids {
                                if ilo == il || ilo == ir || ilo == iup {
                                    continue;
                                }
                                let lob = nbox(ilo);
                                if is_finite_box(lob)
                                    && lob.1 >= 0.20
                                    && lob.1 <= ub.3 + 0.08
                                    && lob.3 >= 0.94
                                    && (lob.2 - lob.0) * cw <= 1.45
                                    && ((0.5 * (lob.0 + lob.2) - 0.5 * (ub.0 + ub.2)).abs() * cw
                                        <= 0.85)
                                    && rb.0 >= ub.0.min(lob.0) + 0.05
                                    && rb.2 >= ub.2.max(lob.2) + 0.05
                                {
                                    matches.push(vec![il, ir, iup, ilo]);
                                }
                            }
                        }
                    }
                }
            }
            _ => return None,
        }
        if matches.len() != 1 {
            return None;
        }
        let mut seq = matches.pop()?;
        for &st_id in &stub_ids {
            let sb = &cell[st_id];
            let sx = 0.5 * (sb.left + sb.right);
            let sy = 0.5 * (sb.top + sb.bottom);
            let best_pos = (0..seq.len())
                .min_by(|&a, &b| {
                    let d2 = |pos: usize| {
                        let cb = &cell[seq[pos]];
                        let px = sx.clamp(cb.left, cb.right);
                        let py = sy.clamp(cb.top, cb.bottom);
                        (sx - px).powi(2) + (sy - py).powi(2)
                    };
                    d2(a).total_cmp(&d2(b))
                })
                .unwrap();
            seq.insert(best_pos + 1, st_id);
        }
        let canonical = seq == (0..cell.len()).collect::<Vec<_>>();
        if allow_any_order || canonical {
            Some(stub_ids.len())
        } else {
            None
        }
    };
    let check_xin_subcell =
        |sub: &[Vec<[f64; 2]>], allow_any_order: bool, allow_stub: bool| -> Option<usize> {
            let cell = uf_batches(sub);
            check_xin_batches(&cell, sub, allow_any_order, allow_stub)
        };

    type PosExpect = (char, usize, usize, usize);
    type ExpectedCfg<'a> = (&'a str, f32, bool, &'a [PosExpect]);
    let idx_of = |ch: char| targets.iter().position(|&c| c == ch).unwrap();
    let expected: &[ExpectedCfg<'_>] = &[
        (
            "64_def",
            64.0,
            false,
            &[
                ('快', 0, 4, 1),
                ('慢', 0, 3, 0),
                ('怕', 0, 3, 0),
                ('悟', 0, 3, 0),
                ('恰', 0, 2, 0),
                ('慎', 0, 4, 0),
                ('性', 0, 3, 0),
                ('恢', 0, 3, 0),
                ('怯', 0, 3, 0),
                ('怵', 0, 3, 0),
                ('惘', 0, 3, 0),
                ('惧', 0, 3, 0),
            ],
        ),
        (
            "80_def",
            80.0,
            false,
            &[
                ('快', 0, 3, 0),
                ('怕', 0, 3, 0),
                ('怪', 0, 3, 0),
                ('惜', 0, 4, 1),
                ('情', 0, 3, 0),
                ('怀', 0, 3, 0),
                ('怜', 0, 3, 0),
                ('悦', 0, 3, 0),
                ('惯', 0, 3, 0),
                ('慎', 0, 3, 0),
                ('性', 0, 3, 0),
                ('怯', 0, 3, 0),
                ('惕', 0, 3, 0),
                ('惦', 0, 3, 0),
                ('惨', 0, 3, 0),
                ('惮', 0, 3, 0),
            ],
        ),
        (
            "64_m14",
            64.0,
            true,
            &[
                ('快', 0, 3, 0),
                ('忙', 0, 3, 0),
                ('怕', 0, 3, 0),
                ('怪', 0, 3, 0),
                ('惜', 0, 3, 0),
                ('怀', 0, 3, 0),
                ('怜', 0, 3, 0),
                ('悔', 0, 3, 0),
                ('恼', 0, 3, 0),
                ('恰', 0, 3, 0),
                ('悄', 0, 3, 0),
                ('忆', 0, 3, 0),
                ('恒', 0, 3, 0),
                ('惧', 0, 3, 0),
                ('惮', 0, 3, 0),
            ],
        ),
        (
            "80_m14",
            80.0,
            true,
            &[
                ('快', 0, 3, 0),
                ('忙', 0, 3, 0),
                ('怕', 0, 3, 0),
                ('怪', 0, 3, 0),
                ('惊', 0, 3, 0),
                ('惜', 0, 3, 0),
                ('情', 0, 3, 0),
                ('怀', 0, 3, 0),
                ('怜', 0, 3, 0),
                ('悔', 0, 4, 0),
                ('悦', 0, 3, 0),
                ('惯', 0, 3, 0),
                ('惭', 0, 3, 0),
                ('慨', 0, 3, 0),
                ('性', 0, 3, 0),
                ('怯', 0, 3, 0),
                ('怵', 0, 3, 0),
                ('惘', 0, 4, 0),
                ('惦', 0, 3, 0),
                ('惧', 0, 3, 0),
                ('惨', 0, 3, 0),
                ('惮', 0, 3, 0),
            ],
        ),
    ];

    let negs: Vec<char> = targets[40..].to_vec();
    assert_eq!(negs.len(), 60);
    let mut total_pos = 0usize;
    let mut total_stubs = 0usize;
    for &(label, font_size, margin_14mm, pos_list) in expected {
        let pages = run_pages(text.clone(), font_size, 7, margin_14mm);
        for &(ch, start, end, exp_stubs) in pos_list {
            let st = &pages[idx_of(ch)];
            assert!(
                separable(st, start, end),
                "{ch} ({label}) window {start}..{end} must be endpoint-separable"
            );
            let got_stubs = check_xin_subcell(&st[start..end], false, true).unwrap_or_else(|| {
                panic!("{ch} ({label}) window {start}..{end} did not match canonical Rule 0a-35")
            });
            assert_eq!(got_stubs, exp_stubs, "{ch} ({label}) stub count mismatch");
            total_pos += 1;
            total_stubs += got_stubs;
        }
        for &neg in &negs {
            let st = &pages[idx_of(neg)];
            if (2..=6).contains(&st.len()) {
                assert!(
                    check_xin_subcell(st, true, true).is_none(),
                    "{neg} ({label}) full glyph matched Rule 0a-35"
                );
            }
            for win_len in 2..=6 {
                if win_len > st.len() {
                    continue;
                }
                for start in 0..=(st.len() - win_len) {
                    let end = start + win_len;
                    if !separable(st, start, end) {
                        continue;
                    }
                    assert!(
                        check_xin_subcell(&st[start..end], true, true).is_none(),
                        "{neg} ({label}) separable window {start}..{end} matched Rule 0a-35"
                    );
                }
            }
            let bs = uf_batches(st);
            if bs.len() >= 4 {
                let cl = bs.iter().map(|b| b.left).fold(f64::INFINITY, f64::min);
                let ct = bs.iter().map(|b| b.top).fold(f64::INFINITY, f64::min);
                let cr = bs.iter().map(|b| b.right).fold(f64::NEG_INFINITY, f64::max);
                let cb = bs
                    .iter()
                    .map(|b| b.bottom)
                    .fold(f64::NEG_INFINITY, f64::max);
                let cw = cr - cl;
                let ch_mm = cb - ct;
                if cw >= 2.0 && ch_mm >= 4.80 {
                    for rcut in [0.49_f64, 0.45, 0.39, 0.34] {
                        let lcut = (rcut - 0.05).clamp(0.34, 0.42);
                        let is_left =
                            |b: &GroupEntry| b.left <= cl + lcut * cw && b.right <= cl + rcut * cw;
                        let lb: Vec<GroupEntry> =
                            bs.iter().filter(|b| is_left(b)).cloned().collect();
                        let rb_cnt = bs.len() - lb.len();
                        if (2..=5).contains(&lb.len())
                            && rb_cnt >= 2
                            && lb.iter().map(|b| b.left).fold(f64::INFINITY, f64::min)
                                <= cl + 0.05 * cw
                            && bs
                                .iter()
                                .filter(|b| !is_left(b))
                                .all(|b| b.left >= cl + 0.12 * cw)
                            && bs.iter().any(|b| !is_left(b) && b.top <= ct + 0.55 * ch_mm)
                            && bs.iter().any(|b| !is_left(b) && b.right >= cl + 0.72 * cw)
                        {
                            assert!(
                                check_xin_batches(&lb, st, true, true).is_none(),
                                "{neg} ({label}) is_xin_left partition (rcut={rcut}) matched Rule 0a-35"
                            );
                        }
                    }
                }
            }
        }
    }
    assert_eq!(total_pos, 65, "expected 65 canonical Rule 0a-35 subcells");
    assert_eq!(total_stubs, 2, "expected 2 micro-stubs across 65 subcells");
}

#[test]
fn rule_0a36_shou_compounds_real_font_order() {
    use handwriting_core::writerstudio::{Compensation, Mode, Options, generate};
    use handwriting_core::{
        Cancellation, FontBook, LayoutStyle, Limits, Parameters, RenderRequest,
    };
    use serde_json::Value;
    use std::path::Path;

    let font_path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/font_assets/霞鹜文楷.ttf");
    let font_bytes = std::fs::read(&font_path).expect("bundled LXGW WenKai font");
    let fonts = FontBook::new(&font_bytes, &[]).expect("load FontBook");

    let run_pages =
        |text: String, font_size: f32, seed: u64, margin_14mm: bool| -> Vec<Vec<Vec<[f64; 2]>>> {
            let params = if margin_14mm {
                let scale = 1036.0f32 / 1000.0;
                Parameters {
                    width: Some(1036),
                    height: Some(420),
                    font_size: font_size * scale,
                    line_spacing: (font_size * 1.9).round() * scale,
                    left_margin: 98.0,
                    right_margin: 98.0,
                    top_margin: 98.0,
                    bottom_margin: 98.0,
                    layout_style: LayoutStyle::Homework,
                    strikethrough_probability: 0.0,
                    seed,
                    preview: false,
                    ..Parameters::default()
                }
            } else {
                Parameters {
                    width: Some(1000),
                    height: Some(405),
                    font_size,
                    line_spacing: (font_size * 1.9).round(),
                    layout_style: LayoutStyle::Homework,
                    strikethrough_probability: 0.0,
                    seed,
                    preview: false,
                    ..Parameters::default()
                }
            };
            let options = Options {
                width_mm: 148.0,
                pen_mm: 0.35,
                compensation: Compensation::Off,
                mode: Mode::Hybrid,
                dot_dab: false,
                page: None,
            };
            let req = RenderRequest {
                text,
                params,
                fonts: fonts.clone(),
                limits: Limits::default(),
                background: None,
                extra_backgrounds: Vec::new(),
            };
            let book = generate(&req, options, &Cancellation::default(), |_| Ok(())).unwrap();
            let mut buf = Vec::new();
            book.write_plotter_json(&mut buf, &Cancellation::default())
                .unwrap();
            let json: Value = serde_json::from_slice(&buf).unwrap();
            json["pages"]
                .as_array()
                .unwrap()
                .iter()
                .map(|pg| {
                    let mut out = Vec::new();
                    for blk in pg["blocks"].as_array().unwrap() {
                        for st in blk["strokes"].as_array().unwrap() {
                            if st["kind"].as_str() == Some("extra") {
                                continue;
                            }
                            let pts: Vec<[f64; 2]> = st["pts"]
                                .as_array()
                                .unwrap()
                                .iter()
                                .map(|p| [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()])
                                .collect();
                            if pts.len() >= 2 {
                                out.push(pts);
                            }
                        }
                    }
                    out
                })
                .collect()
        };

    // Exact 100-char stream shared with compare_corpus_r8.py (POS=40, clean 扌/手-free NEG=60).
    let pos_shou =
        "打把拉推抽提找报接持换排挑摆指按操折拆托投抗抢护批抓抖扭抚拓押招拦拟拥拨择挂挖挣";
    let neg_shou = "物牧特牲牺林材村松板枝枯柄秋科种租积称移程地场块坡城埋理环现班才寸干于丰利邦刊针钉钟铁银铜汗江汁池河法快怕忙仁他住行往得";
    let targets: Vec<char> = pos_shou.chars().chain(neg_shou.chars()).collect();
    assert_eq!(pos_shou.chars().count(), 40);
    assert_eq!(neg_shou.chars().count(), 60);
    assert_eq!(targets.len(), 100);
    let text = targets
        .iter()
        .map(char::to_string)
        .collect::<Vec<_>>()
        .join("\n---\n");

    #[derive(Clone)]
    struct GroupEntry {
        left: f64,
        top: f64,
        right: f64,
        bottom: f64,
        idxs: Vec<usize>,
    }

    let uf_batches = |sub: &[Vec<[f64; 2]>]| -> Vec<GroupEntry> {
        let n = sub.len();
        let mut parent: Vec<usize> = (0..n).collect();
        let find = |p: &mut [usize], mut x: usize| -> usize {
            while p[x] != x {
                p[x] = p[p[x]];
                x = p[x];
            }
            x
        };
        let tol2 = 0.205_f64.powi(2);
        for (i, si) in sub.iter().enumerate() {
            let ei = [si[0], *si.last().unwrap()];
            for (j, sj) in sub.iter().enumerate().skip(i + 1) {
                let ej = [sj[0], *sj.last().unwrap()];
                if ei.iter().any(|p| {
                    ej.iter()
                        .any(|q| (p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2) <= tol2)
                }) {
                    let ri = find(&mut parent, i);
                    let rj = find(&mut parent, j);
                    if ri != rj {
                        parent[rj] = ri;
                    }
                }
            }
        }
        let mut group_order: Vec<usize> = Vec::new();
        let mut group_members: Vec<Vec<usize>> = Vec::new();
        for i in 0..n {
            let r = find(&mut parent, i);
            if let Some(pos) = group_order.iter().position(|&x| x == r) {
                group_members[pos].push(i);
            } else {
                group_order.push(r);
                group_members.push(vec![i]);
            }
        }
        group_members
            .into_iter()
            .map(|idxs| {
                let mut left = f64::INFINITY;
                let mut top = f64::INFINITY;
                let mut right = f64::NEG_INFINITY;
                let mut bottom = f64::NEG_INFINITY;
                for &idx in &idxs {
                    for &p in &sub[idx] {
                        left = left.min(p[0]);
                        top = top.min(p[1]);
                        right = right.max(p[0]);
                        bottom = bottom.max(p[1]);
                    }
                }
                GroupEntry {
                    left,
                    top,
                    right,
                    bottom,
                    idxs,
                }
            })
            .collect()
    };

    let separable = |all: &[Vec<[f64; 2]>], start: usize, end: usize| -> bool {
        let tol2 = 0.205_f64.powi(2);
        for si in all.iter().take(end).skip(start) {
            for (j, sj) in all.iter().enumerate() {
                if (start..end).contains(&j) {
                    continue;
                }
                for pa in [si[0], *si.last().unwrap()] {
                    for pb in [sj[0], *sj.last().unwrap()] {
                        if (pa[0] - pb[0]).powi(2) + (pa[1] - pb[1]).powi(2) <= tol2 {
                            return false;
                        }
                    }
                }
            }
        }
        true
    };

    // 1:1 mirror of `try_rule_0a36_shou` (JSON coordinates are already Y-down mm).
    let check_shou_batches = |cell: &[GroupEntry],
                              sub: &[Vec<[f64; 2]>],
                              allow_any_order: bool,
                              allow_stub: bool|
     -> Option<usize> {
        type NormBox = (f64, f64, f64, f64);
        if !(3..=6).contains(&cell.len()) {
            return None;
        }
        let mut c_left = f64::INFINITY;
        let mut c_top = f64::INFINITY;
        let mut c_right = f64::NEG_INFINITY;
        let mut c_bottom = f64::NEG_INFINITY;
        for b in cell {
            c_left = c_left.min(b.left);
            c_top = c_top.min(b.top);
            c_right = c_right.max(b.right);
            c_bottom = c_bottom.max(b.bottom);
        }
        let cw = c_right - c_left;
        let ch = c_bottom - c_top;
        if !(c_left.is_finite()
            && c_top.is_finite()
            && c_right.is_finite()
            && c_bottom.is_finite()
            && cw.is_finite()
            && ch.is_finite()
            && cw >= 1.80
            && ch >= 4.50
            && ch >= 1.48 * cw
            && ch <= 3.60 * cw)
        {
            return None;
        }
        let nbox = |i: usize| -> NormBox {
            let b = &cell[i];
            (
                (b.left - c_left) / cw,
                (b.top - c_top) / ch,
                (b.right - c_left) / cw,
                (b.bottom - c_top) / ch,
            )
        };
        let is_finite_box = |nb: NormBox| {
            nb.0.is_finite()
                && nb.1.is_finite()
                && nb.2.is_finite()
                && nb.3.is_finite()
                && nb.0 <= nb.2
                && nb.1 <= nb.3
        };
        let mut stub_ids = Vec::new();
        let mut core_ids = Vec::new();
        for i in 0..cell.len() {
            let nb = nbox(i);
            if !is_finite_box(nb) {
                return None;
            }
            if (nb.2 - nb.0) <= 0.12 && (nb.3 - nb.1) <= 0.06 {
                stub_ids.push(i);
            } else {
                core_ids.push(i);
            }
        }
        if stub_ids.len() > 1
            || (!allow_stub && !stub_ids.is_empty())
            || !(3..=5).contains(&core_ids.len())
        {
            return None;
        }
        for &st_id in &stub_ids {
            let sb = nbox(st_id);
            let near_core = core_ids.iter().any(|&ci| {
                let cb = nbox(ci);
                sb.0 <= cb.2 + 0.10
                    && sb.2 >= cb.0 - 0.10
                    && sb.1 <= cb.3 + 0.08
                    && sb.3 >= cb.1 - 0.08
            });
            if !near_core {
                return None;
            }
        }
        let collect_pts_yd = |i: usize| -> Option<Vec<(f64, f64)>> {
            let mut pts = Vec::new();
            for &si in &cell[i].idxs {
                for &p in sub.get(si)? {
                    let x = (p[0] - c_left) / cw;
                    let y = (p[1] - c_top) / ch;
                    if !(x.is_finite() && y.is_finite()) {
                        return None;
                    }
                    pts.push((x, y));
                }
            }
            if pts.len() < 2 {
                return None;
            }
            Some(pts)
        };
        let core_pts: Vec<Option<Vec<(f64, f64)>>> = (0..cell.len())
            .map(|i| {
                if core_ids.contains(&i) {
                    collect_pts_yd(i)
                } else {
                    None
                }
            })
            .collect();
        if core_ids.iter().any(|&i| core_pts[i].is_none()) {
            return None;
        }
        let is_rising_seg = |i: usize, min_dx: f64, min_dy: f64, max_slope: f64| -> bool {
            let Some(pts) = core_pts[i].as_deref() else {
                return false;
            };
            let (Some(&a), Some(&b)) = (pts.first(), pts.last()) else {
                return false;
            };
            let (p0, p1) = if a.0 <= b.0 { (a, b) } else { (b, a) };
            let dx = p1.0 - p0.0;
            let dy = p0.1 - p1.1;
            dx.is_finite() && dy.is_finite() && dx >= min_dx && dy >= min_dy && dy <= max_slope * dx
        };
        let valid_hbar = |i: usize| -> Option<NormBox> {
            let nb = nbox(i);
            let pts = core_pts[i].as_deref()?;
            let (&a, &b) = (pts.first()?, pts.last()?);
            let (p0, p1) = if a.0 <= b.0 { (a, b) } else { (b, a) };
            let dx = p1.0 - p0.0;
            let dy = (p1.1 - p0.1).abs();
            if is_finite_box(nb)
                && dx.is_finite()
                && dy.is_finite()
                && (nb.2 - nb.0) >= 0.62
                && (nb.3 - nb.1) <= 0.13
                && nb.1 >= 0.16
                && nb.3 <= 0.40
                && dx >= 0.58
                && dy <= 0.35 * dx
            {
                Some(nb)
            } else {
                None
            }
        };
        let valid_full_shugou = |i: usize| -> Option<(NormBox, f64)> {
            let nb = nbox(i);
            if !(is_finite_box(nb) && nb.1 <= 0.10 && nb.3 >= 0.90 && nb.0 <= 0.55 && nb.2 <= 0.88)
            {
                return None;
            }
            let pts = core_pts[i].as_deref()?;
            let mut upper: Vec<f64> = pts
                .iter()
                .filter(|p| p.1 >= 0.12 && p.1 <= 0.72)
                .map(|p| p.0)
                .collect();
            if upper.is_empty() {
                upper = pts.iter().filter(|p| p.1 <= 0.76).map(|p| p.0).collect();
            }
            let lower: Vec<f64> = pts.iter().filter(|p| p.1 >= 0.78).map(|p| p.0).collect();
            if upper.is_empty() || lower.is_empty() {
                return None;
            }
            let shaft_x = upper.iter().sum::<f64>() / upper.len() as f64;
            let up_min = upper.iter().copied().fold(f64::INFINITY, f64::min);
            let up_max = upper.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            let bot_min_x = lower.iter().copied().fold(f64::INFINITY, f64::min);
            let dx_n = shaft_x - bot_min_x;
            let mid: Vec<f64> = pts
                .iter()
                .filter(|p| p.1 >= 0.55 && p.1 <= 0.76)
                .map(|p| p.0)
                .collect();
            let mid_ok = mid.is_empty() || {
                let mid_mean = mid.iter().sum::<f64>() / mid.len() as f64;
                mid_mean.is_finite() && (mid_mean - shaft_x).abs() <= 0.18
            };
            if shaft_x.is_finite()
                && up_min.is_finite()
                && up_max.is_finite()
                && bot_min_x.is_finite()
                && dx_n.is_finite()
                && (0.35..=0.78).contains(&shaft_x)
                && (up_max - up_min) <= 0.28
                && dx_n >= 0.16
                && dx_n * cw >= 0.55
                && mid_ok
            {
                Some((nb, shaft_x))
            } else {
                None
            }
        };
        let valid_up_stem = |i: usize| -> Option<(NormBox, f64)> {
            let nb = nbox(i);
            if !(is_finite_box(nb)
                && nb.1 <= 0.10
                && (0.38..=0.68).contains(&nb.3)
                && (nb.2 - nb.0) <= 0.36)
            {
                return None;
            }
            let pts = core_pts[i].as_deref()?;
            let sx = pts.iter().map(|p| p.0).sum::<f64>() / pts.len() as f64;
            let min_x = pts.iter().map(|p| p.0).fold(f64::INFINITY, f64::min);
            let max_x = pts.iter().map(|p| p.0).fold(f64::NEG_INFINITY, f64::max);
            if sx.is_finite()
                && min_x.is_finite()
                && max_x.is_finite()
                && (0.35..=0.78).contains(&sx)
                && (max_x - min_x) <= 0.32
            {
                Some((nb, sx))
            } else {
                None
            }
        };
        let valid_lo_hook = |i: usize, up_b: NormBox, up_sx: f64| -> Option<NormBox> {
            let nb = nbox(i);
            if !(is_finite_box(nb)
                && nb.3 >= 0.90
                && nb.1 >= 0.34
                && nb.1 <= up_b.3 + 0.12
                && nb.1 >= up_b.3 - 0.18
                && nb.2 <= 0.88)
            {
                return None;
            }
            let pts = core_pts[i].as_deref()?;
            let top_xs: Vec<f64> = pts
                .iter()
                .filter(|p| p.1 <= nb.1 + 0.22)
                .map(|p| p.0)
                .collect();
            let lower: Vec<f64> = pts.iter().filter(|p| p.1 >= 0.78).map(|p| p.0).collect();
            if top_xs.is_empty() || lower.is_empty() {
                return None;
            }
            let lo_top_x = top_xs.iter().sum::<f64>() / top_xs.len() as f64;
            let bot_min_x = lower.iter().copied().fold(f64::INFINITY, f64::min);
            let dx_n = up_sx - bot_min_x;
            if lo_top_x.is_finite()
                && bot_min_x.is_finite()
                && dx_n.is_finite()
                && (lo_top_x - up_sx).abs() <= 0.20
                && dx_n >= 0.16
                && dx_n * cw >= 0.55
            {
                Some(nb)
            } else {
                None
            }
        };
        let ti_pair_ok = |il: usize, ir: usize, hb: NormBox, sx: f64| -> bool {
            let tl = nbox(il);
            let tr = nbox(ir);
            is_finite_box(tl)
                && is_finite_box(tr)
                && tl.1 >= hb.3 - 0.02
                && tr.1 >= hb.3 - 0.02
                && tl.3 <= 0.78
                && tr.3 <= 0.76
                && tl.0 <= sx - 0.15
                && tl.2 <= sx + 0.14
                && tr.0 >= sx - 0.14
                && tr.2 >= sx + 0.15
                && tl.1 >= tr.1 + 0.04
                && tl.3 >= tr.3 + 0.04
                && is_rising_seg(il, 0.20, 0.02, 0.85)
                && is_rising_seg(ir, 0.16, 0.02, 0.95)
        };
        let mut matches: Vec<Vec<usize>> = Vec::new();
        match core_ids.len() {
            3 => {
                for &ih in &core_ids {
                    let Some(hb) = valid_hbar(ih) else {
                        continue;
                    };
                    for &iv in &core_ids {
                        if iv == ih {
                            continue;
                        }
                        let Some((_, sx)) = valid_full_shugou(iv) else {
                            continue;
                        };
                        if !(hb.0 <= sx - 0.16 && hb.2 >= sx + 0.16) {
                            continue;
                        }
                        for &iti in &core_ids {
                            if iti == ih || iti == iv {
                                continue;
                            }
                            let ti = nbox(iti);
                            if is_finite_box(ti)
                                && ti.1 >= hb.3 - 0.02
                                && ti.3 <= 0.78
                                && ti.0 <= sx - 0.15
                                && ti.2 >= sx + 0.12
                                && is_rising_seg(iti, 0.38, 0.05, 0.90)
                            {
                                matches.push(vec![ih, iv, iti]);
                            }
                        }
                    }
                }
            }
            4 => {
                for &ih in &core_ids {
                    let Some(hb) = valid_hbar(ih) else {
                        continue;
                    };
                    for &iv in &core_ids {
                        if iv == ih {
                            continue;
                        }
                        let Some((_, sx)) = valid_full_shugou(iv) else {
                            continue;
                        };
                        if !(hb.0 <= sx - 0.16 && hb.2 >= sx + 0.16) {
                            continue;
                        }
                        for &itl in &core_ids {
                            if itl == ih || itl == iv {
                                continue;
                            }
                            for &itr in &core_ids {
                                if itr == ih || itr == iv || itr == itl {
                                    continue;
                                }
                                if ti_pair_ok(itl, itr, hb, sx) {
                                    matches.push(vec![ih, iv, itl, itr]);
                                }
                            }
                        }
                    }
                }
                for &ih in &core_ids {
                    let Some(hb) = valid_hbar(ih) else {
                        continue;
                    };
                    for &iu in &core_ids {
                        if iu == ih {
                            continue;
                        }
                        let Some((up_b, sx)) = valid_up_stem(iu) else {
                            continue;
                        };
                        if !(hb.0 <= sx - 0.16 && hb.2 >= sx + 0.16) {
                            continue;
                        }
                        for &il in &core_ids {
                            if il == ih || il == iu {
                                continue;
                            }
                            let Some(lo_b) = valid_lo_hook(il, up_b, sx) else {
                                continue;
                            };
                            for &iti in &core_ids {
                                if iti == ih || iti == iu || iti == il {
                                    continue;
                                }
                                let ti = nbox(iti);
                                if is_finite_box(ti)
                                    && ti.1 >= hb.3 - 0.02
                                    && ti.3 <= 0.78
                                    && ti.0 <= sx - 0.15
                                    && ti.2 >= sx + 0.12
                                    && ti.1 <= lo_b.1 + 0.08
                                    && ti.3 >= up_b.3 - 0.08
                                    && is_rising_seg(iti, 0.38, 0.05, 0.90)
                                {
                                    matches.push(vec![ih, iu, il, iti]);
                                }
                            }
                        }
                    }
                }
            }
            5 => {
                for &ih in &core_ids {
                    let Some(hb) = valid_hbar(ih) else {
                        continue;
                    };
                    for &iu in &core_ids {
                        if iu == ih {
                            continue;
                        }
                        let Some((up_b, sx)) = valid_up_stem(iu) else {
                            continue;
                        };
                        if !(hb.0 <= sx - 0.16 && hb.2 >= sx + 0.16) {
                            continue;
                        }
                        for &il in &core_ids {
                            if il == ih || il == iu {
                                continue;
                            }
                            if valid_lo_hook(il, up_b, sx).is_none() {
                                continue;
                            }
                            for &itl in &core_ids {
                                if itl == ih || itl == iu || itl == il {
                                    continue;
                                }
                                for &itr in &core_ids {
                                    if itr == ih || itr == iu || itr == il || itr == itl {
                                        continue;
                                    }
                                    if ti_pair_ok(itl, itr, hb, sx) {
                                        matches.push(vec![ih, iu, il, itl, itr]);
                                    }
                                }
                            }
                        }
                    }
                }
            }
            _ => return None,
        }
        if matches.len() != 1 {
            return None;
        }
        let mut seq = matches.pop()?;
        for &st_id in &stub_ids {
            let sb = &cell[st_id];
            let sx = 0.5 * (sb.left + sb.right);
            let sy = 0.5 * (sb.top + sb.bottom);
            let best_pos = (0..seq.len())
                .min_by(|&a, &b| {
                    let d2 = |pos: usize| {
                        let cb = &cell[seq[pos]];
                        let px = sx.clamp(cb.left, cb.right);
                        let py = sy.clamp(cb.top, cb.bottom);
                        (sx - px).powi(2) + (sy - py).powi(2)
                    };
                    d2(a).total_cmp(&d2(b))
                })
                .unwrap();
            seq.insert(best_pos + 1, st_id);
        }
        let canonical = seq == (0..cell.len()).collect::<Vec<_>>();
        if allow_any_order || canonical {
            Some(stub_ids.len())
        } else {
            None
        }
    };
    let check_shou_subcell =
        |sub: &[Vec<[f64; 2]>], allow_any_order: bool, allow_stub: bool| -> Option<usize> {
            let cell = uf_batches(sub);
            check_shou_batches(&cell, sub, allow_any_order, allow_stub)
        };

    type PosExpect = (char, usize, usize, usize);
    type ExpectedCfg<'a> = (&'a str, f32, bool, &'a [PosExpect]);
    let idx_of = |ch: char| targets.iter().position(|&c| c == ch).unwrap();
    let expected: &[ExpectedCfg<'_>] = &[
        (
            "64_def",
            64.0,
            false,
            &[
                ('打', 0, 4, 0),
                ('排', 0, 4, 0),
                ('挑', 0, 5, 1),
                ('摆', 0, 4, 0),
                ('折', 0, 4, 0),
                ('拆', 0, 4, 0),
                ('投', 0, 4, 0),
                ('抓', 0, 4, 0),
                ('抖', 0, 4, 0),
                ('抚', 0, 4, 0),
                ('招', 0, 4, 0),
                ('拟', 0, 4, 0),
                ('择', 0, 4, 0),
                ('挂', 0, 4, 0),
            ],
        ),
        (
            "80_def",
            80.0,
            false,
            &[
                ('打', 0, 4, 0),
                ('换', 0, 4, 0),
                ('摆', 0, 4, 0),
                ('指', 0, 4, 0),
                ('按', 0, 4, 0),
                ('操', 0, 4, 0),
                ('折', 0, 4, 0),
                ('拆', 0, 4, 0),
                ('抗', 0, 4, 0),
                ('抢', 0, 4, 0),
                ('护', 0, 4, 0),
                ('批', 0, 4, 0),
                ('抖', 0, 4, 0),
                ('扭', 0, 5, 1),
                ('抚', 0, 4, 0),
                ('拓', 0, 4, 0),
                ('招', 0, 4, 0),
                ('拟', 0, 4, 0),
                ('拨', 0, 4, 0),
                ('择', 0, 4, 0),
                ('挂', 0, 4, 0),
            ],
        ),
        (
            "64_m14",
            64.0,
            true,
            &[
                ('打', 0, 4, 0),
                ('指', 0, 4, 0),
                ('折', 0, 4, 0),
                ('托', 0, 4, 0),
                ('投', 0, 4, 0),
                ('抗', 0, 4, 0),
                ('护', 0, 4, 0),
                ('抖', 0, 4, 0),
                ('扭', 0, 4, 0),
                ('抚', 0, 4, 0),
                ('押', 0, 4, 0),
                ('招', 0, 4, 0),
                ('拟', 0, 4, 0),
                ('拥', 0, 4, 0),
                ('择', 0, 4, 0),
                ('挂', 0, 4, 0),
            ],
        ),
        (
            "80_m14",
            80.0,
            true,
            &[
                ('打', 0, 4, 0),
                ('把', 0, 4, 0),
                ('持', 0, 4, 0),
                ('换', 0, 4, 0),
                ('挑', 0, 4, 0),
                ('摆', 0, 4, 0),
                ('指', 0, 4, 0),
                ('按', 0, 4, 0),
                ('操', 0, 4, 0),
                ('折', 0, 4, 0),
                ('拆', 0, 4, 0),
                ('托', 0, 4, 0),
                ('抗', 0, 4, 0),
                ('护', 0, 4, 0),
                ('抖', 0, 4, 0),
                ('扭', 0, 4, 0),
                ('拓', 0, 4, 0),
                ('押', 0, 4, 0),
                ('招', 0, 4, 0),
                ('拟', 0, 4, 0),
                ('拥', 0, 4, 0),
                ('拨', 0, 4, 0),
                ('择', 0, 4, 0),
                ('挂', 0, 4, 0),
            ],
        ),
    ];

    let negs: Vec<char> = targets[40..].to_vec();
    assert_eq!(negs.len(), 60);
    let mut total_pos = 0usize;
    let mut total_stubs = 0usize;
    for &(label, font_size, margin_14mm, pos_list) in expected {
        let pages = run_pages(text.clone(), font_size, 7, margin_14mm);
        for &(ch, start, end, exp_stubs) in pos_list {
            let st = &pages[idx_of(ch)];
            assert!(
                separable(st, start, end),
                "{ch} ({label}) window {start}..{end} must be endpoint-separable"
            );
            let got_stubs = check_shou_subcell(&st[start..end], false, true).unwrap_or_else(|| {
                panic!("{ch} ({label}) window {start}..{end} did not match canonical Rule 0a-36")
            });
            assert_eq!(got_stubs, exp_stubs, "{ch} ({label}) stub count mismatch");
            total_pos += 1;
            total_stubs += got_stubs;
        }
        for &neg in &negs {
            let st = &pages[idx_of(neg)];
            if (3..=6).contains(&st.len()) {
                assert!(
                    check_shou_subcell(st, true, true).is_none(),
                    "{neg} ({label}) full glyph matched Rule 0a-36"
                );
            }
            for win_len in 3..=6 {
                if win_len > st.len() {
                    continue;
                }
                for start in 0..=(st.len() - win_len) {
                    let end = start + win_len;
                    if !separable(st, start, end) {
                        continue;
                    }
                    assert!(
                        check_shou_subcell(&st[start..end], true, true).is_none(),
                        "{neg} ({label}) separable window {start}..{end} matched Rule 0a-36"
                    );
                }
            }
            let bs = uf_batches(st);
            if bs.len() >= 5 {
                let cl = bs.iter().map(|b| b.left).fold(f64::INFINITY, f64::min);
                let ct = bs.iter().map(|b| b.top).fold(f64::INFINITY, f64::min);
                let cr = bs.iter().map(|b| b.right).fold(f64::NEG_INFINITY, f64::max);
                let cb = bs
                    .iter()
                    .map(|b| b.bottom)
                    .fold(f64::NEG_INFINITY, f64::max);
                let cw = cr - cl;
                let ch_mm = cb - ct;
                if cw >= 2.2 && ch_mm >= 4.50 {
                    for rcut in [0.54_f64, 0.52, 0.49, 0.45, 0.42, 0.38] {
                        let lcut = (rcut - 0.10).min(0.32);
                        let is_left =
                            |b: &GroupEntry| b.left <= cl + lcut * cw && b.right <= cl + rcut * cw;
                        let lb: Vec<GroupEntry> =
                            bs.iter().filter(|b| is_left(b)).cloned().collect();
                        let rb_cnt = bs.len() - lb.len();
                        if (3..=6).contains(&lb.len())
                            && rb_cnt >= 2
                            && lb.iter().map(|b| b.left).fold(f64::INFINITY, f64::min)
                                <= cl + 0.06 * cw
                            && bs
                                .iter()
                                .filter(|b| !is_left(b))
                                .all(|b| b.left >= cl + 0.12 * cw)
                            && bs.iter().any(|b| !is_left(b) && b.top <= ct + 0.55 * ch_mm)
                            && bs.iter().any(|b| !is_left(b) && b.right >= cl + 0.72 * cw)
                        {
                            assert!(
                                check_shou_batches(&lb, st, true, true).is_none(),
                                "{neg} ({label}) is_shou_left partition (rcut={rcut}) matched Rule 0a-36"
                            );
                        }
                    }
                }
            }
        }
    }
    assert_eq!(total_pos, 75, "expected 75 canonical Rule 0a-36 subcells");
    assert_eq!(total_stubs, 2, "expected 2 micro-stubs across 75 subcells");
}
