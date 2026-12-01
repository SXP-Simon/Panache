use super::*;
use crate::{
    Guide as PaperGuide,
    review::{Bounds, TextSample},
};
use image::Rgba;

fn sample() -> PageSample {
    PageSample {
        text: vec![],
        baselines: vec![],
        drawings: vec![],
        table_candidates: vec![],
        content_sha256: String::new(),
    }
}

fn glyph(x: u32, top: u32, bottom: u32, baseline: f32) -> TextSample {
    TextSample {
        bounds: Bounds::from_corners(
            [[x, top], [x + 8, top], [x + 8, bottom + 1], [x, bottom + 1]]
                .map(|p| p.map(|v| v as f32)),
        ),
        source_baseline: baseline as i32,
        baseline,
        stretch: 1.,
        paper_vertical_scale: 1.,
    }
}

#[test]
fn measures_visible_strokes_and_endpoint_on_the_original_paper() {
    let guides: Vec<_> = [48, 78, 108]
        .into_iter()
        .enumerate()
        .map(|(i, y)| PaperGuide {
            via: Vec::new(),
            row: i as u16,
            left: [50, y],
            right: [180, y],
        })
        .collect();
    let layout = PaperLayout::from_guides(240, 150, &guides).unwrap();
    let mut paper = RgbaImage::from_pixel(240, 150, Rgba([230, 230, 230, 255]));
    // The supplied guides are 10 px too high and stop inside the true lines.
    for (left, y) in [(40, 28), (30, 58), (20, 88), (10, 118)] {
        for x in left..210 {
            for yy in y - 1..=y + 1 {
                paper[(x, yy)] = Rgba([110, 110, 110, 255]);
            }
        }
    }
    // A darker neighboring header is closer to the first virtual guide.
    // The other rows establish which side of the virtual guide carries its ruling.
    for x in 20..215 {
        paper[(x, 40)] = Rgba([40, 40, 40, 255]);
    }
    let mut finished = paper.clone();
    let mut sample = sample();
    for (x, min_y, max_y, baseline) in [(53, 37, 50, 48.), (70, 65, 87, 78.), (76, 94, 107, 108.)] {
        // The padded glyph bounds touch a rule even when the visible writing clears it.
        sample.text.push(glyph(x, min_y - 4, max_y + 5, baseline));
        for y in min_y..=max_y {
            finished[(x + 2, y)] = Rgba([10, 10, 10, 255]);
        }
    }
    let evidence = measure(
        &layout,
        &sample,
        &paper,
        &finished,
        &Cancellation::default(),
    )
    .unwrap();
    let rows = evidence["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0]["start_offset_px"], 25);
    assert_eq!(rows[0]["guide_to_paper_center_dy_px"], 10.);
    assert_eq!(rows[0]["min_upper_clearance_px"], 7.);
    assert_eq!(rows[0]["min_lower_clearance_px"], 6.);
    assert_eq!(rows[1]["min_lower_clearance_px"], -1.);
    assert_eq!(rows[0]["status"], "sampled_clearance");
    assert_eq!(rows[1]["status"], "ink_near_or_across_ruling");
    assert_eq!(rows[1]["start_offset_px"], 52);
    assert_eq!(
        rows[2]["median_glyph_height_in_cells"],
        rows[0]["median_glyph_height_in_cells"]
    );
    let check = report(&evidence, "sample", 3, 2, 1);
    assert_eq!(check["preview_arguments"]["region"], rows[1]["region"]);
    assert_eq!(check["possible_contact_cells"], 1);
    assert_eq!(check["start_offset_range"]["max"], 68.);
    assert_eq!(check["glyph_height_range"]["max_row"], 1);
}

#[test]
fn reports_shared_cells_and_skips_ambiguous_ink_between_rows() {
    let layout = PaperLayout::from_guides(
        220,
        140,
        &[40, 70, 100]
            .into_iter()
            .enumerate()
            .map(|(row, y)| PaperGuide {
                row: row as u16,
                left: [10, y],
                right: [210, y],
                via: vec![],
            })
            .collect::<Vec<_>>(),
    )
    .unwrap();
    let paper = RgbaImage::from_fn(220, 140, |_, y| {
        if y % 30 == 10 {
            Rgba([90, 90, 90, 255])
        } else {
            Rgba([230, 230, 230, 255])
        }
    });
    let mut finished = paper.clone();
    let mut sample = sample();
    sample.text.push(glyph(20, 14, 34, 40.));
    let mut moved = glyph(40, 18, 37, 40.);
    moved.source_baseline = 70;
    sample.text.push(moved);
    for (x, y) in [(22, 25), (42, 28), (92, 70)] {
        finished[(x, y)] = Rgba([0, 0, 0, 255]);
    }
    // The visible stroke lies inside both rows' overlapping boxes.
    sample.text.push(glyph(90, 63, 77, 70.));
    sample.text.push(glyph(90, 66, 85, 100.));
    // A diagram fully covers the first glyph of a later row. The next
    // visible letter cannot establish that row's left inset.
    let corners = [[14., 108.], [38., 108.], [38., 130.], [14., 130.]];
    sample.drawings.push(crate::review::Drawing {
        id: 42,
        kind: "image",
        layout_offset: 0,
        paper_corners: corners,
        photo_corners: corners,
        details: None,
    });
    sample.text.push(glyph(20, 111, 126, 130.));
    sample.text.push(glyph(68, 111, 126, 130.));
    for x in [21, 70] {
        finished[(x, 117)] = Rgba([0, 0, 0, 255]);
    }
    let data = measure(
        &layout,
        &sample,
        &paper,
        &finished,
        &Cancellation::default(),
    )
    .unwrap();
    assert_eq!(data["rows"][0]["status"], "multiple_layout_rows_in_cell");
    assert_eq!(data["rows"][3]["partial"], true);
    assert!(data["rows"][3]["first_ink"].is_null());
    assert!(data["rows"][3]["start_offset_px"].is_null());
    for row in [1, 2] {
        let item = &data["rows"][row];
        assert_eq!(item["status"], "insufficient_evidence");
        assert!(item["min_lower_clearance_px"].is_null());
        assert!(item["first_ink"].is_null());
    }
}

#[test]
fn unsupported_guides_and_invisible_writing_stay_unverified() {
    let layout = PaperLayout::from_guides(
        180,
        100,
        &[
            PaperGuide {
                via: Vec::new(),
                row: 0,
                left: [16, 48],
                right: [160, 48],
            },
            PaperGuide {
                via: Vec::new(),
                row: 1,
                left: [16, 78],
                right: [160, 78],
            },
        ],
    )
    .unwrap();
    let mut paper = RgbaImage::from_pixel(180, 100, Rgba([240; 4]));
    // Isolated dark decorations at the center do not support a full ruling.
    for y in [18, 48] {
        for x in 81..91 {
            paper[(x, y)] = Rgba([80, 80, 80, 255]);
        }
    }
    let mut finished = paper.clone();
    let mut sample = sample();
    sample.text.push(glyph(32, 32, 46, 48.));
    for write in [false, true] {
        if write {
            finished[(33, 39)] = Rgba([32, 32, 32, 255]);
        }
        let evidence = measure(
            &layout,
            &sample,
            &paper,
            &finished,
            &Cancellation::default(),
        )
        .unwrap();
        let row = &evidence["rows"][0];
        assert_eq!(row["status"], "insufficient_evidence");
        assert_eq!(row["partial"], true);
        assert!(row["ruling_left_x"].is_null());
        assert!(row["min_lower_clearance_px"].is_null());
        assert_eq!(row["first_ink"].is_array(), write);
    }
}
