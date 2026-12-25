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
