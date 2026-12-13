use handwriting_core::{Cancellation, render::plotter::Sheet};

fn sheet(source: &str) -> Sheet {
    let mut sheet: Sheet = serde_json::from_str(include_str!("../examples/plotter.json")).unwrap();
    sheet.items.truncate(1);
    sheet.items[0].source = source.to_owned();
    sheet
}

#[test]
fn svg_and_json_preserve_separate_strokes_and_physical_coordinates() {
    let cancel = Cancellation::default();
    let (page, _) =
        sheet(r"\begin{circuitikz}\draw (0,0) -- (4,0); \draw (0,2) -- (4,2);\end{circuitikz}")
            .render(&cancel, false)
            .unwrap();
    let output = serde_json::to_value(&page).unwrap();
    assert_eq!(output["unit"], "mm");
    assert_eq!(output["origin"], "top-left");
    let svg = page.svg();
    assert!(svg.contains(r#"width="148mm" height="210mm" viewBox="0 0 148 210""#));
    assert!(svg.contains(r#"fill="none""#));
    assert!(!svg.contains("<text") && !svg.contains("<image"));
    let lines: Vec<Vec<(f32, f32)>> = serde_json::from_value(output["strokes"].clone()).unwrap();
    assert_eq!(lines.len(), 2);
    assert_eq!(svg.matches("<path ").count(), lines.len());
    for line in &lines {
        let (a, b) = (line[0], line.last().unwrap());
        assert!((b.0 - a.0 - 70.).abs() < 0.001);
        assert_eq!(b.1, a.1);
        assert!(svg.contains(&format!("M{} {}", a.0, a.1)));
    }
    assert!((lines[0][0].1 - lines[1][0].1 - 35.).abs() < 0.001);
}

#[test]
fn terminal_clipping_preserves_one_wire_and_two_circles() {
    let (page, _) = sheet(r"\begin{circuitikz}\draw (0,0) to[short,o-o] (4,0);\end{circuitikz}")
        .render(&Cancellation::default(), false)
        .unwrap();
    assert_eq!(page.svg().matches("<path ").count(), 3);
}

#[test]
fn a_composed_page_replays_native_ink_at_the_same_positions() {
    let sheet: Sheet = serde_json::from_str(include_str!("../examples/plotter.json")).unwrap();
    let cancel = Cancellation::default();
    let (page, reference) = sheet.render(&cancel, true).unwrap();
    let original = reference.unwrap();
    let replay = page.preview();
    assert_eq!(original.dimensions(), replay.dimensions());
    assert_eq!(page.svg(), sheet.render(&cancel, false).unwrap().0.svg());
    let mut hits = 0;
    for (x, y, p) in original.enumerate_pixels() {
        if p[0] < 80 {
            assert!(replay[(x, y)][0] < 245, "missing ink at {x},{y}");
            hits += 1;
        }
    }
    assert!(hits > 1000);
}

#[test]
fn unsupported_text_and_bad_geometry_never_partially_export() {
    for bad in [
        "∇中文",
        "∫x",
        "α/字",
        " ",
        "α\nβ",
        r"\begin{circuitikz}\draw (0,0) to[R,l=$R$] (2,0);\end{circuitikz}",
        r"\begin{circuitikz}\draw (0,0) to[R,*-*] (2,0);\end{circuitikz}",
        r"\begin{circuitikz}[flowchart]\draw (0,0) node[rectangle]{开始};\end{circuitikz}",
        r"\begin{circuitikz}\draw (0,0) to[unknown] (3,0);\end{circuitikz}",
    ] {
        let mut input = sheet("α");
        input.items.extend(sheet(bad).items);
        let Err(error) = input.render(&Cancellation::default(), false) else {
            panic!("{bad}")
        };
        assert!(error.message.contains("第 2 项"), "{error}");
    }
    let mut input = sheet("α");
    input.items[0].x_mm = 147.8;
    assert!(input.render(&Cancellation::default(), false).is_err());
    input.items[0].x_mm = f32::NAN;
    assert!(input.render(&Cancellation::default(), false).is_err());
    let cancelled = Cancellation::default();
    cancelled.cancel();
    assert!(sheet("β").render(&cancelled, false).is_err());
}
