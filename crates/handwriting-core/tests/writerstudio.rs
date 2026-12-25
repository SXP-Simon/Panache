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
