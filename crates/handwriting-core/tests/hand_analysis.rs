#[path = "support/hand_analysis.rs"]
mod fixture;
use fixture::{png, sample};
use handwriting_core::{
    Cancellation, Limits,
    hand_profile::{Mode, Options, Profile},
};
use image::{Rgba, RgbaImage};
use std::path::PathBuf;

fn photo(markers: usize) -> RgbaImage {
    let grid = sample();
    RgbaImage::from_fn(850, 1130, |x, y| {
        // Different vertical and horizontal vanishing points, left-to-right shadow.
        let scale = 1. + 0.00012 * y as f32 - 0.000035 * x as f32;
        let u = ((x as f32 - 90. + 0.04 * y as f32) / scale).round() as i32;
        let v = ((y as f32 - 215. - 0.05 * x as f32) / scale).round() as i32;
        let mut color = Rgba([255u8; 4]);
        if (0..624).contains(&u) && (0..416).contains(&v) {
            color = grid[(u as u32, v as u32)];
            if u % 104 <= 1 || v % 104 <= 1 {
                color = Rgba([112, 124, 138, 255]);
            }
        }
        for (cx, cy) in [(-16, -16), (640, -16), (640, 432), (-16, 432)]
            .into_iter()
            .take(markers)
        {
            let d = (u - cx).abs().max((v - cy).abs());
            if (6..12).contains(&d) {
                color = Rgba([0, 0, 0, 255]);
            }
        }
        for c in &mut color.0[..3] {
            *c = (*c as f32 * (0.53 + x as f32 / 1800.)).round() as u8;
        }
        color
    })
}

#[test]
fn registers_a_shadowed_page_and_rejects_a_missing_corner() {
    let cancel = Cancellation::default();
    let crop = Profile::read(&png(&sample()), &cancel).unwrap();
    assert!(!crop.rectified);
    let p = Profile::read(&png(&photo(4)), &cancel).unwrap();
    assert!(p.rectified);
    assert_eq!((p.samples, p.rows), (24, 4));
    assert!((p.pitch_x_px - 200.).abs() < 2. && (p.pitch_y_px - 200.).abs() < 2.);
    assert!((p.aspect - crop.aspect).abs() < 0.04);
    for i in 0..3 {
        assert!(p.ink_rgb[i].abs_diff(crop.ink_rgb[i]) < 12);
    }
    assert!(Profile::read(&png(&photo(3)), &cancel).is_err());
}

#[test]
fn separates_slanted_notes_and_does_not_assign_labels() {
    let grid = sample();
    let photo = RgbaImage::from_fn(624, 492, |x, y| {
        let py = y as i32 - (x as f32 * 0.085).round() as i32;
        if (0..416).contains(&py) {
            grid[(x, py as u32)]
        } else {
            Rgba([255; 4])
        }
    });
    let p = Profile::read_mode(
        &png(&photo),
        Mode::Notes,
        &Limits::default(),
        &Cancellation::default(),
    )
    .unwrap();
    assert_eq!((p.rows, p.samples), (4, 24));
    assert!(p.rectified);
    assert!((p.pitch_y_px - 104.).abs() < 3.);
    assert!((p.pitch_x_px - 104.).abs() < 3.);
    let blank = RgbaImage::from_pixel(500, 350, Rgba([255; 4]));
    assert!(
        Profile::read_mode(
            &png(&blank),
            Mode::Notes,
            &Limits::default(),
            &Cancellation::default()
        )
        .is_err()
    );
}

#[test]
fn transparent_guided_samples_produce_independent_tuning_for_each_face() {
    let mut grid = sample();
    for p in grid.pixels_mut() {
        if p[0] == 255 {
            *p = Rgba([0; 4]);
        }
    }
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/font_assets");
    let names = ["李国夫手写体.ttf", "华阳手写体.ttf", "霞鹜文楷.ttf"].map(str::to_owned);
    let options = Options {
        mode: Mode::Guided,
        target_size: 50,
    };
    let analysis = options
        .analyze(
            &png(&grid),
            &dir,
            &names,
            &Limits::default(),
            &Cancellation::default(),
        )
        .unwrap();
    assert_eq!(analysis.candidates.len(), 3);
    assert_eq!(analysis.changes, analysis.candidates[0].changes);
    for c in &analysis.candidates {
        assert_eq!(c.changes["font"], c.font);
        assert_eq!(c.changes["ink"], "#203652");
        assert_eq!(c.changes["font_size"], 50.);
    }
    let json = serde_json::to_string(&analysis).unwrap();
    assert!(!json.contains("cells") && !json.contains("assets") && json.len() < 4096);
}

#[test]
fn validates_limits_formats_and_cancellation() {
    let cancel = Cancellation::default();
    let input = png(&sample());
    let limits = Limits {
        max_pixels: 1024,
        ..Default::default()
    };
    assert_eq!(
        Profile::read_mode(&input, Mode::Sheet, &limits, &cancel)
            .err()
            .unwrap()
            .code,
        "image_limit"
    );
    assert_eq!(
        Profile::read(b"not a photo", &cancel).err().unwrap().code,
        "invalid_image"
    );
    cancel.cancel();
    for mode in [Mode::Guided, Mode::Sheet, Mode::Notes] {
        assert_eq!(
            Profile::read_mode(&input, mode, &Limits::default(), &cancel)
                .err()
                .unwrap()
                .code,
            "cancelled"
        );
    }
}
