use handwriting_core::{
    Cancellation, FontBook, Limits, Parameters, RenderRequest,
    fine_edit::{self, Adjustment, Adjustments},
    writerstudio::{self, Compensation, Mode, Options},
};
use serde_json::{Value, json};

const WIRE: &str = r"\begin{circuitikz}\draw (0,0) -- (3,0);\end{circuitikz}";

fn request(text: &str, fine: bool) -> RenderRequest {
    RenderRequest {
        text: text.to_owned(),
        params: Parameters {
            width: Some(740),
            height: Some(1050),
            font_size: 46.,
            line_spacing: 80.,
            left_margin: 76.,
            top_margin: 108.,
            right_margin: 65.,
            bottom_margin: 84.,
            preview: false,
            seed: 23,
            strikethrough_probability: 0.,
            font_size_sigma: 0.,
            hand_drawn_tables: true,
            perturb_theta_sigma: 0.04,
            perturb_x_sigma: 2.,
            perturb_y_sigma: 1.,
            ink_layers: true,
            fine_edit: fine,
            ..Parameters::default()
        },
        fonts: FontBook::new(include_bytes!("../assets/latin/Handlee-Regular.ttf"), &[]).unwrap(),
        limits: Limits::default(),
        background: None,
        extra_backgrounds: vec![],
    }
}

fn opts(mode: Mode) -> Options {
    Options {
        width_mm: 148.,
        pen_mm: 0.35,
        compensation: Compensation::Off,
        mode,
        dot_dab: false,
        page: None,
    }
}

fn project(r: &RenderRequest, options: Options) -> Value {
    let c = Cancellation::default();
    let book = writerstudio::generate(r, options, &c, |_| Ok(())).unwrap();
    let mut bytes = Vec::new();
    book.write(&mut bytes, &c).unwrap();
    serde_json::from_slice(&bytes).unwrap()
}

fn native(v: &Value) -> usize {
    v["metadata"]["panache"]["pages"][0]["native_strokes"]
        .as_u64()
        .unwrap() as usize
}
fn strokes(v: &Value) -> Vec<Value> {
    v["doc"]["objects"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|o| o["strokes"].as_array().unwrap().iter().cloned())
        .collect()
}

fn edit(id: u32) -> Adjustment {
    serde_json::from_value(json!({"id":id,"dx":38,"dy":44,"scale":121,"angle":17,"opacity":100}))
        .unwrap()
}

#[test]
fn division_taps_survive_project_and_default_machine_rounding() {
    let mut r = request("⟦ ÷ | ÷ ; ── ; ÷ | ÷ ⟧", false);
    r.params.math_writing_style = handwriting_core::MathWritingStyle::Loose;
    r.params.top_margin = 42.;
    r.params.font_size = 1.;
    r.params.perturb_x_sigma = 0.;
    r.params.perturb_y_sigma = 0.;
    r.params.perturb_theta_sigma = 0.;
    let mut options = opts(Mode::Hybrid);
    options.width_mm = 10.;
    for side in [344, 2000] {
        r.params.width = Some(side);
        r.params.height = Some(side);
        let doc = project(&r, options);
        assert_eq!(native(&doc), 18); // Six grid lines and four three-stroke signs.
        for stroke in strokes(&doc) {
            let mut pts = stroke["pts"].as_array().unwrap().iter().map(|p| {
                let x = p[0].as_f64().unwrap();
                let y = 10. - p[1].as_f64().unwrap();
                format!("{x:.3},{y:.3}")
            });
            let first = pts.next().unwrap();
            assert!(pts.any(|p| p != first), "{side} px: {stroke}");
        }
    }
}

#[test]
fn thinned_grid_text_and_wires_survive_a_dark_junction() {
    let source = format!(
        r"ABCD
{WIRE}
⟦ AA | B ; ── ; 3 | 9 ⟧
\begin{{circuitikz}}\draw (0,0) -- (3,0); \draw (1.5,-1) -- (1.5,1); \draw (1.5,0) node[circ]{{}}; \end{{circuitikz}}
⟦ cancel: xyz ⟧"
    );
    for fine in [false, true] {
        let mut r = request(&source, fine);
        for mode in [Mode::Centerline, Mode::Hybrid] {
            r.params.ink_thickness = 0.;
            let baseline = project(&r, opts(mode));
            let length = |p: &Value| {
                p["metadata"]["panache"]["pages"][0]["pen_down_mm"]
                    .as_f64()
                    .unwrap()
            };
            for strength in [-1., -2.] {
                r.params.ink_thickness = strength;
                let thin = project(&r, opts(mode));
                assert!(length(&thin) > length(&baseline) * 0.9);
                assert_eq!(native(&thin), native(&baseline));
            }
        }
    }
}

#[test]
fn faint_local_edits_survive_beside_opaque_ink_but_hidden_ink_stays_hidden() {
    let mut r = request(&format!("AB\n{WIRE}"), true);
    let (key, boxes) = fine_edit::inspect_page(&r, 1, &Cancellation::default()).unwrap();
    for id in [
        boxes.iter().find(|b| b.is_native_diagram).unwrap().id,
        boxes[0].id,
    ] {
        let set = |r: &mut RenderRequest, opacity: u8, thickness: i8| {
            let edit = Adjustment {
                dx: 0,
                dy: 0,
                scale: 100,
                angle: 0,
                opacity,
                thickness,
                ..edit(id)
            };
            r.params.fine_edits = Some(Adjustments {
                key: key.clone(),
                glyphs: vec![edit],
            });
        };
        for mode in [Mode::Hybrid, Mode::Centerline] {
            set(&mut r, 0, 0);
            let hidden = project(&r, opts(mode));
            let length = |p: &Value| {
                p["metadata"]["panache"]["pages"][0]["pen_down_mm"]
                    .as_f64()
                    .unwrap()
            };
            set(&mut r, 100, 0);
            let original = project(&r, opts(mode));
            let delta = length(&original) - length(&hidden);
            assert!(delta > 2.);
            for (opacity, thickness) in [(20, 0), (35, 0), (100, -20), (35, -20)] {
                set(&mut r, opacity, thickness);
                let faded = project(&r, opts(mode));
                assert!(length(&faded) > length(&hidden) + delta * 0.8);
                assert_eq!(native(&faded), native(&original));
            }
        }
    }
}

#[test]
fn a_dark_illustration_does_not_hide_the_text_or_change_with_the_pen() {
    use base64::{Engine, engine::general_purpose::STANDARD};
    let axes = image::RgbaImage::from_fn(240, 75, |x, y| {
        let mark = ((15..18).contains(&x) && (12..65).contains(&y))
            || ((64..67).contains(&y) && (15..210).contains(&x));
        image::Rgba(if mark { [0, 0, 0, 255] } else { [255; 4] })
    });
    let data = STANDARD.encode(handwriting_core::export::png(&axes).unwrap());
    let source =
        format!("A B  6.09\n⟦ A | B ; ── ; 3 | 9 ⟧\n![图|40%](data:image/png;base64,{data})");
    for (fine, layers) in [(false, false), (false, true), (true, true)] {
        let mut r = request(&source, fine);
        r.params.ink_layers = layers;
        for mode in [Mode::Hybrid, Mode::Centerline] {
            r.params.ink_opacity = 100;
            r.params.fill[3] = 255;
            let original = project(&r, opts(mode));
            // The chart occupies the bottom band. At 22% opacity even the
            // darkest text is below one third of the chart's peak.
            if layers {
                r.params.ink_opacity = 22;
            } else {
                r.params.fill[3] = 56;
            }
            let faint = project(&r, opts(mode));
            let chart = |doc: &Value| {
                strokes(doc)
                    .iter()
                    .filter(|s| s["pts"][0][1].as_f64().unwrap() < 136.)
                    .cloned()
                    .collect::<Vec<_>>()
            };
            assert!(!chart(&original).is_empty());
            assert_eq!(chart(&faint), chart(&original));
            assert!(strokes(&faint).len() >= chart(&original).len() + native(&faint) + 14);
            let pen_down = |doc: &Value| {
                doc["metadata"]["panache"]["pages"][0]["pen_down_mm"]
                    .as_f64()
                    .unwrap()
            };
            assert!(pen_down(&faint) > pen_down(&original) * 0.9);
            r.params.fill[3] = 0;
            let hidden = project(&r, opts(mode));
            assert_eq!(strokes(&hidden), chart(&original));
        }
    }
}

#[test]
fn fading_a_letter_under_a_translucent_pen_does_not_invent_width_passes() {
    let mut r = request("B\nB", true);
    r.params.ink_opacity = 40;
    r.params.font_size = 122.;
    r.params.line_spacing = 170.;
    r.params.ink_depth_sigma = 0.;
    r.params.perturb_x_sigma = 0.;
    r.params.perturb_y_sigma = 0.;
    r.params.perturb_theta_sigma = 0.;
    let (key, boxes) = fine_edit::inspect_page(&r, 1, &Cancellation::default()).unwrap();
    r.params.fine_edits = Some(Adjustments {
        key,
        glyphs: vec![Adjustment {
            dx: 0,
            dy: 0,
            scale: 100,
            angle: 0,
            opacity: 30,
            ..edit(boxes[1].id)
        }],
    });
    for compensation in [Compensation::Light, Compensation::Full] {
        let book = project(
            &r,
            Options {
                compensation,
                ..opts(Mode::Hybrid)
            },
        );
        let kinds = book["metadata"]["panache"]["pages"][0]["stroke_kinds"]
            .as_str()
            .unwrap();
        let mut rows = [String::new(), String::new()];
        for (stroke, kind) in strokes(&book).iter().zip(kinds.chars()) {
            let lower = stroke["pts"][0][1].as_f64().unwrap() < 145.;
            rows[usize::from(lower)].push(kind);
        }
        assert!(rows[0].contains('E'));
        assert!(rows[1].contains('C'));
        assert!(!rows[1].contains('E'));
    }
}

#[test]
fn fading_still_respects_erased_areas_and_rounded_zero() {
    use fine_edit::OpacityRamp;
    let mut r = request(WIRE, true);
    let c = Cancellation::default();
    let (key, boxes) = fine_edit::inspect_page(&r, 1, &c).unwrap();
    let id = boxes[0].id;
    for (opacity, ramp, global, blank) in [
        (100, Some(OpacityRamp([[0, 0], [100, 0]])), 100, true),
        (1, None, 1, true),
        (100, Some(OpacityRamp([[0, 20], [100, 35]])), 100, false),
    ] {
        r.params.ink_opacity = global;
        r.params.fine_edits = Some(Adjustments {
            key: key.clone(),
            glyphs: vec![Adjustment {
                dx: 0,
                dy: 0,
                scale: 100,
                angle: 0,
                opacity,
                opacity_ramp: ramp,
                ..edit(id)
            }],
        });
        for mode in [Mode::Centerline, Mode::Hybrid] {
            let result = writerstudio::generate(&r, opts(mode), &c, |_| Ok(()));
            if blank {
                assert_eq!(
                    result.err().expect("fully transparent").code,
                    "writerstudio_blank"
                );
            } else {
                assert!(result.unwrap().pages()[0].travel_mm() > 40.);
            }
        }
    }
}

#[test]
fn an_all_native_page_needs_neither_raster_ink_nor_extra_passes() {
    for fine in [false, true] {
        let r = request(WIRE, fine);
        let mut options = opts(Mode::Hybrid);
        options.compensation = Compensation::Full;
        let result = project(&r, options);
        assert_eq!(native(&result), 1);
        assert_eq!(strokes(&result).len(), 1);
        assert_eq!(
            result["metadata"]["panache"]["pages"][0]["extra_strokes"],
            0
        );
        assert_eq!(project(&r, options), result);
        let mut r = r;
        r.params.seed = 42;
        assert_ne!(strokes(&result), strokes(&project(&r, options)));
    }
}

#[test]
fn fine_native_paths_follow_the_same_pivot_as_the_raster() {
    let mut r = request(WIRE, true);
    let before = project(&r, opts(Mode::Hybrid));
    let (key, boxes) = fine_edit::inspect_page(&r, 1, &Cancellation::default()).unwrap();
    assert_eq!(boxes.len(), 1);
    let [x, y, w, h] = boxes[0].bounds;
    let (cx, cy) = (x as f64 + w as f64 / 2., y as f64 + h as f64 / 2.);
    let adjustment = edit(boxes[0].id);
    let (sin, cos) = f64::from(adjustment.angle).to_radians().sin_cos();
    r.params.fine_edits = Some(Adjustments {
        key,
        glyphs: vec![adjustment],
    });
    let moved = project(&r, opts(Mode::Hybrid));
    let line = |v: &Value| strokes(v)[0]["pts"].as_array().unwrap().clone();
    let a = line(&before);
    let b = line(&moved);
    assert_eq!(native(&moved), 1);
    assert!(a.len() >= 2);
    assert_eq!(a.len(), b.len());
    for (a, b) in a.iter().zip(b) {
        let u = a[0].as_f64().unwrap() / 0.2 - cx;
        let v = (210. - a[1].as_f64().unwrap()) / 0.2 - cy;
        let expect_x = (cx + 38. + 1.21 * (u * cos - v * sin)) * 0.2;
        let expect_y = 210. - (cy + 44. + 1.21 * (v * cos + u * sin)) * 0.2;
        assert!((b[0].as_f64().unwrap() - expect_x).abs() < 0.001);
        assert!((b[1].as_f64().unwrap() - expect_y).abs() < 0.001);
    }
}

#[test]
fn hidden_warped_and_clipped_tiles_fall_back_without_resurrecting_ink() {
    let mut r = request(&format!("{}\nA", WIRE), true);
    let (key, boxes) = fine_edit::inspect_page(&r, 1, &Cancellation::default()).unwrap();
    let id = boxes.iter().find(|b| b.is_native_diagram).unwrap().id;
    for change in [
        Adjustment {
            opacity: 0,
            ..edit(id)
        },
        Adjustment {
            warp: Some([1., 0., 3., 0., 1., 2., 0.0002, 0.]),
            ..edit(id)
        },
        Adjustment {
            dx: -190,
            ..edit(id)
        },
    ] {
        r.params.fine_edits = Some(Adjustments {
            key: key.clone(),
            glyphs: vec![change],
        });
        let fallback = project(&r, opts(Mode::Hybrid));
        assert_eq!(native(&fallback), 0);
        assert_eq!(
            strokes(&fallback),
            strokes(&project(&r, opts(Mode::Centerline)))
        );
    }
}

#[test]
fn mixed_text_cells_and_rules_survive_page_selection_and_scaling() {
    let mut r = request(
        "A B\n---\n⟦ ── ; | U | I | ; ╌╌ ; | 2.0 | 0.2 | ; ── ⟧\nR = (U)/(I)",
        false,
    );
    r.params.width = Some(320);
    for fine in [true, false] {
        r.params.fine_edit = fine;
        let options = opts(Mode::Hybrid);
        let book = project(&r, options);
        let plain = project(&r, opts(Mode::Centerline));
        assert_eq!(
            book["doc"]["pages"][0]["objects"],
            plain["doc"]["pages"][0]["objects"]
        );
        let one = project(
            &r,
            Options {
                page: Some(2),
                ..options
            },
        );
        assert!(native(&one) > 6);
        assert!(strokes(&one).len() > native(&one) + 5);
        assert_eq!(one["doc"]["objects"], book["doc"]["pages"][1]["objects"]);
        assert_eq!(book["doc"]["pages"].as_array().unwrap().len(), 2);
    }
}

#[test]
fn source_tags_describe_the_final_strokes_without_changing_the_object_schema() {
    let r = request(
        "U = 2.0 V\n---\n⟦ ── ; | U | I | ; ── ; | 2.0 | 0.2 | ; ── ⟧",
        false,
    );
    let options = Options {
        pen_mm: 0.18,
        compensation: Compensation::Full,
        ..opts(Mode::Hybrid)
    };
    let book = project(&r, options);
    let meta = &book["metadata"]["panache"]["pages"];
    let tagged = |v: &Value| v["stroke_kinds"].as_str().unwrap().to_owned();
    assert!(!tagged(&meta[0]).contains('N'));
    let codes = tagged(&meta[1]);
    assert!(codes.contains('C') && codes.contains('N') && codes.contains('E'));
    let second = project(
        &r,
        Options {
            page: Some(2),
            ..options
        },
    );
    let items = strokes(&second);
    assert_eq!(tagged(&second["metadata"]["panache"]["pages"][0]), codes);
    assert_eq!(codes.len(), items.len());
    assert_eq!(codes.matches('N').count(), native(&second));
    assert_eq!(
        codes.matches('E').count() as u64,
        meta[1]["extra_strokes"].as_u64().unwrap()
    );
    assert!(
        items.iter().all(|s| s.as_object().unwrap().len() == 2
            && s["closed"] == false
            && s["pts"].is_array())
    );
}

#[test]
fn transparent_ink_does_not_turn_into_solid_wires() {
    let cancel = Cancellation::default();
    for fine in [false, true] {
        let mut r = request(WIRE, fine);
        r.params.ink_opacity = 1;
        r.params.fill[3] = 1;
        for mode in [Mode::Centerline, Mode::Hybrid] {
            let err = writerstudio::generate(&r, opts(mode), &cancel, |_| Ok(()))
                .err()
                .expect("a line with fully rounded-away final alpha must be absent");
            assert_eq!(err.code, "writerstudio_blank");
        }
    }
}

#[test]
fn sampled_zero_concentration_does_not_turn_into_a_wire() {
    let mut r = request(WIRE, false);
    let p = &mut r.params;
    p.width = Some(460);
    p.height = Some(310);
    p.left_margin = 75.;
    p.top_margin = 100.;
    p.bottom_margin = 80.;
    p.font_size = 40.;
    p.perturb_x_sigma = 0.;
    p.perturb_y_sigma = 0.;
    p.perturb_theta_sigma = 0.;
    p.word_spacing_sigma = 0.;
    p.ink_depth_sigma = 200.;
    p.seed = 9;
    for mode in [Mode::Centerline, Mode::Hybrid] {
        let err = writerstudio::generate(&r, opts(mode), &Cancellation::default(), |_| Ok(()))
            .err()
            .expect("seed 9 produces no ink on the layered image");
        assert_eq!(err.code, "writerstudio_blank");
    }
}

#[test]
fn dense_previous_pages_do_not_consume_the_selected_pages_plotter_budget() {
    let dashes = (0..26)
        .map(|row| format!(r"\draw[densely dashed] (0,{row}) -- (150,{row});"))
        .collect::<String>();
    let circuit = format!(r"\begin{{circuitikz}}{dashes}\end{{circuitikz}}");
    let mut r = request(
        &format!("{}\nZ\n---\nA", vec![circuit; 5].join("\n")),
        false,
    );
    let p = &mut r.params;
    p.width = Some(1940);
    p.height = Some(1780);
    p.font_size = 6.;
    p.line_spacing = 9.;
    p.word_spacing_sigma = 0.;
    p.perturb_x_sigma = 0.;
    p.perturb_y_sigma = 0.;
    p.perturb_theta_sigma = 0.;
    p.ink_layers = false;
    let cancel = Cancellation::default();
    let full = opts(Mode::Hybrid);
    // The first page alone exceeds the plotter's path limit.
    let err = writerstudio::generate(&r, full, &cancel, |_| Ok(()))
        .err()
        .unwrap();
    assert_eq!(err.code, "writerstudio_limit");
    let second = Options {
        page: Some(2),
        ..full
    };
    let got = project(&r, second);
    assert_eq!(got["metadata"]["panache"]["pages"][0]["page"], 2);
    let reference = project(
        &r,
        Options {
            mode: Mode::Centerline,
            ..second
        },
    );
    assert_eq!(got["doc"], reference["doc"]);
}

#[test]
fn a_dot_survives_without_compensation_and_moves_with_its_wire() {
    let source = r"\begin{circuitikz}\draw (0,0) to[short,*-*] (4,0);\end{circuitikz}";
    let mut r = request(source, true);
    let check = |v: &Value| {
        assert_eq!(native(v), 3);
        assert_eq!(strokes(v).len(), 3);
        assert_eq!(v["metadata"]["panache"]["pages"][0]["extra_strokes"], 0);
        // Find the wire by its span. The first point of each fill is the contact.
        let sets: Vec<_> = strokes(v)
            .iter()
            .map(|s| serde_json::from_value::<Vec<[f64; 2]>>(s["pts"].clone()).unwrap())
            .collect();
        let span = |s: &[[f64; 2]]| (s[0][0] - s.last().unwrap()[0]).abs();
        let wire = sets.iter().find(|s| span(s) > 10.).unwrap();
        for contact in [wire[0], *wire.last().unwrap()] {
            let dot = sets
                .iter()
                .find(|s| span(s) < 10. && (s[0][0] - contact[0]).hypot(s[0][1] - contact[1]) < 0.3)
                .unwrap();
            assert!(dot.len() >= 16);
            assert!(dot.iter().any(|p| (p[1] - dot[0][1]).abs() > 0.2));
        }
    };
    let opt = opts(Mode::Hybrid);
    check(&project(&r, opt));
    let (key, boxes) = fine_edit::inspect_page(&r, 1, &Cancellation::default()).unwrap();
    r.params.fine_edits = Some(Adjustments {
        key,
        glyphs: vec![edit(boxes[0].id)],
    });
    let moved = project(&r, opt);
    check(&moved);
    assert_eq!(
        strokes(&moved),
        strokes(&project(
            &r,
            Options {
                compensation: Compensation::Full,
                ..opt
            }
        ))
    );
}

#[test]
fn repeated_terminals_on_adjacent_branches_are_plotted_once() {
    for (source, expected) in [
        (r"\draw (0,0) to[short,*-*] (2,0) to[short,*-*] (4,0);", 5),
        (r"\draw (0,0) to[short,o-o] (2,0) to[short,o-o] (4,0);", 5),
        (r"\draw (0,0) to[short,*-*] (2,0) node[circ]{};", 3),
        // An intentionally doubled wire is not a repeated terminal.
        (r"\draw (0,0) -- (2,0); \draw (0,0) -- (2,0);", 2),
        // Identical local coordinates on separate circuits stay independent.
        (r"\draw (0,0) to[short,*-*] (2,0);", 3),
    ] {
        let source = format!(r"\begin{{circuitikz}}{source}\end{{circuitikz}}");
        let r = request(&format!("{source}\n{source}"), true);
        let got = project(&r, opts(Mode::Hybrid));
        assert_eq!(native(&got), expected * 2);
        assert_eq!(strokes(&got).len(), expected * 2);
    }
}

#[test]
fn isolated_open_ports_survive_when_each_ring_shrinks_to_one_pixel() {
    let mut r = request(
        r"\begin{circuitikz}\draw (0,0) to[open,o-o] (500,0);\draw (100,30) -- (180,30);\end{circuitikz}",
        false,
    );
    r.params.width = Some(2080);
    r.params.height = Some(420);
    r.params.font_size = 24.;
    r.params.top_margin = 42.;
    r.params.perturb_x_sigma = 0.;
    r.params.perturb_y_sigma = 0.;
    r.params.perturb_theta_sigma = 0.;
    // At 1800 / 500 pixels per unit the ring radius is just 0.198 px.
    // Both detached terminals must survive beside the separate wire.
    let page = project(&r, opts(Mode::Hybrid));
    assert_eq!(native(&page), 1);
    assert_eq!(strokes(&page).len(), 3);
    let raster = project(&r, opts(Mode::Centerline));
    let taps: Vec<_> = strokes(&raster)
        .into_iter()
        .filter(|s| s["pts"].as_array().unwrap().len() == 2)
        .collect();
    assert_eq!(taps.len(), 2);
    let page_strokes = strokes(&page);
    assert!(taps.iter().all(|tap| page_strokes.contains(tap)));
}

#[test]
fn open_ports_meet_every_lead_without_pixel_staircases() {
    let source = r"\begin{circuitikz}
        \draw (-2,0) to[short,o-o] (0,0) to[short,o-o] (2,0);
        \draw (0,0) to[short,o-o] (2,0.6);
        \end{circuitikz}";
    for (size, seed) in [(22., 23), (46., 23), (61., 32)] {
        let mut r = request(source, true);
        r.params.font_size = size;
        r.params.seed = seed;
        let v = project(&r, opts(Mode::Hybrid));
        assert_eq!(native(&v), 7);
        let all_strokes = strokes(&v);
        let (rings, wires): (Vec<_>, Vec<_>) = all_strokes
            .iter()
            .map(|s| s["pts"].as_array().unwrap())
            .partition(|s| s.first() == s.last());
        assert_eq!((rings.len(), wires.len()), (4, 3));
        for wire in wires {
            for end in [&wire[0], wire.last().unwrap()] {
                assert!(rings.iter().any(|ring| ring.contains(end)), "{size}: {end}");
            }
        }
        for ring in rings {
            let segment = |a: &Value, b: &Value| {
                let x = b[0].as_f64().unwrap() - a[0].as_f64().unwrap();
                let y = b[1].as_f64().unwrap() - a[1].as_f64().unwrap();
                (x, y)
            };
            // Check the turn at the closing point too.
            let n = ring.len() - 1;
            for i in 0..n {
                let (a, b) = segment(&ring[(i + n - 1) % n], &ring[i]);
                let (c, d) = segment(&ring[i], &ring[i + 1]);
                assert!(a * c + b * d > 0.5 * a.hypot(b) * c.hypot(d), "{size}: {i}");
            }
        }
    }
}

#[test]
fn thinned_han_strokes_survive_next_to_dark_letters_digits_and_wires() {
    let font = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/font_assets/李国夫手写体.ttf");
    let mut r = request(&format!("春风落纸\nLab 0123\n{WIRE}"), false);
    r.fonts = FontBook::new(&std::fs::read(font).unwrap(), &[]).unwrap();
    r.params.font_size = 36.;
    r.params.latin_flow = 60;
    r.params.line_spacing_sigma = 0.;
    let lengths = |page: &Value| {
        // Row one is on the 188 px baseline, row two on the 268 px baseline.
        let mut rows = [0.; 2];
        for stroke in strokes(page) {
            let points = stroke["pts"].as_array().unwrap();
            let row = usize::from(points[0][1].as_f64().unwrap() < 168.);
            for pair in points.windows(2) {
                let delta = |i: usize| pair[0][i].as_f64().unwrap() - pair[1][i].as_f64().unwrap();
                rows[row] += delta(0).hypot(delta(1));
            }
        }
        rows
    };
    for fine in [false, true] {
        r.params.fine_edit = fine;
        for mode in [Mode::Hybrid, Mode::Centerline] {
            r.params.han_thickness = 0.;
            let normal = project(&r, opts(mode));
            r.params.han_thickness = -2.;
            let thin = project(&r, opts(mode));
            let [han, other] = lengths(&normal);
            let [thin_han, unchanged] = lengths(&thin);
            assert!(
                han > 0. && thin_han > han * 0.85,
                "{mode:?}, fine={fine}: Han stroke length changed from {han} to {thin_han} mm"
            );
            assert!(
                (other - unchanged).abs() < 1e-6,
                "{mode:?}, fine={fine}: unrelated strokes changed from {other} to {unchanged} mm"
            );
            assert_eq!(native(&thin), native(&normal));
        }
    }
}

#[test]
fn independently_thinned_letters_and_digits_survive_beside_a_darker_row() {
    let length = |p: &Value| {
        p["metadata"]["panache"]["pages"][0]["pen_down_mm"]
            .as_f64()
            .unwrap()
    };
    for fine in [false, true] {
        let mut r = request("0123456789\nABCDEF", fine);
        for mode in [Mode::Hybrid, Mode::Centerline] {
            let control = project(&r, opts(mode));
            for (digits, latin) in [(-2., 0.), (0., -2.)] {
                r.params.digit_thickness = digits;
                r.params.latin_thickness = latin;
                let page = project(&r, opts(mode));
                assert!(
                    length(&page) > 0.85 * length(&control),
                    "{fine} {digits} {latin}"
                );
            }
            r.params.digit_thickness = 0.;
            r.params.latin_thickness = 0.;
        }
    }
}

#[test]
fn thinning_does_not_scatter_the_fragments_of_a_moving_letter() {
    for fine in [false, true] {
        let mut r = request("0123456789\nABCDEF", fine);
        let original = project(&r, opts(Mode::Hybrid));
        r.params.latin_thickness = -1.;
        r.params.digit_thickness = -1.;
        let length = |p: &Value| {
            p["metadata"]["panache"]["pages"][0]["pen_down_mm"]
                .as_f64()
                .unwrap()
        };
        for mode in [Mode::Hybrid, Mode::Centerline] {
            let thin = project(&r, opts(mode));
            // Independent perturbations used to double the number of lifts
            // and drop over a tenth of the ink in this Handlee sample.
            assert!(strokes(&thin).len() * 2 < strokes(&original).len() * 3);
            assert!(length(&thin) > length(&original) * 0.94);
        }
    }
}

#[test]
fn script_recovery_never_writes_pixels_rounded_to_zero() {
    let mut r = request("0123456789\nABCDEF", true);
    r.params.ink_opacity = 40;
    r.params.digit_thickness = -2.;
    let (key, boxes) = fine_edit::inspect_page(&r, 1, &Cancellation::default()).unwrap();
    for opacity in [0, 1, 2] {
        r.params.fine_edits = Some(Adjustments {
            key: key.clone(),
            glyphs: boxes
                .iter()
                .take(10)
                .map(|b| Adjustment {
                    dx: 0,
                    dy: 0,
                    scale: 100,
                    angle: 0,
                    opacity,
                    ..edit(b.id)
                })
                .collect(),
        });
        for mode in [Mode::Hybrid, Mode::Centerline] {
            let page = project(&r, opts(mode));
            // The first baseline is 188 pixels down a 1,050 pixel page at 0.2 mm/px.
            let first = strokes(&page)
                .iter()
                .any(|s| s["pts"][0][1].as_f64().unwrap() > 169.);
            assert_eq!(first, opacity == 2, "opacity {opacity}");
        }
    }
}

#[test]
fn cross_out_slashes_become_native_strokes_without_changing_png() {
    let mut r = request("ABCD", false);
    r.params.strikethrough_probability = 1.0;
    let hybrid = project(&r, opts(Mode::Hybrid));
    let centerline = project(&r, opts(Mode::Centerline));
    assert_eq!(native(&centerline), 0);
    assert!(
        native(&hybrid) >= 4,
        "expected >=4 native cross-out slashes, got {}",
        native(&hybrid)
    );
    let mut png_bytes = Vec::new();
    handwriting_core::generation::generate(
        &r,
        &Cancellation::default(),
        handwriting_core::generation::Output::Preview(&mut |_, bytes| {
            png_bytes = bytes;
            Ok(())
        }),
        |_| Ok(()),
    )
    .unwrap();
    let mut r_clean = request("ABCD", false);
    r_clean.params.strikethrough_probability = 1.0;
    let mut clean_png = Vec::new();
    handwriting_core::generation::generate(
        &r_clean,
        &Cancellation::default(),
        handwriting_core::generation::Output::Preview(&mut |_, bytes| {
            clean_png = bytes;
            Ok(())
        }),
        |_| Ok(()),
    )
    .unwrap();
    assert_eq!(png_bytes, clean_png);
}
