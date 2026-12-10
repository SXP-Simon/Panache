use handwriting_core::{Limits, document};
use lopdf::{Document, Stream, dictionary};

fn fixture(streams: &[&[u8]]) -> Document {
    let mut doc = Document::with_version("1.7");
    let pages = doc.new_object_id();
    let font = doc.add_object(dictionary! {
        "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica", "Encoding" => "WinAnsiEncoding",
    });
    let mut kids = Vec::new();
    for stream in streams {
        let content = doc.add_object(Stream::new(dictionary! {}, stream.to_vec()));
        let page = doc
            .add_object(dictionary! {"Type" => "Page", "Parent" => pages, "Contents" => content});
        kids.push(page.into());
    }
    doc.objects.insert(
        pages,
        dictionary! {
            "Type" => "Pages", "Kids" => kids, "Count" => streams.len() as i64,
            "MediaBox" => vec![0.into(), 0.into(), 600.into(), 800.into()],
            "Resources" => dictionary! {
                "Font" => dictionary! {"F1" => font},
                "ExtGState" => dictionary! {"Hidden" => dictionary! {"ca" => 0.0f32}},
            },
        }
        .into(),
    );
    let catalog = doc.add_object(dictionary! {"Type" => "Catalog", "Pages" => pages});
    doc.trailer.set("Root", catalog);
    doc
}

fn bytes(mut doc: Document) -> Vec<u8> {
    let mut bytes = Vec::new();
    doc.save_to(&mut bytes).unwrap();
    bytes
}

fn extract(streams: &[&[u8]]) -> String {
    document::extract("sample.pdf", &bytes(fixture(streams)), &Limits::default()).unwrap()
}

#[test]
fn text_is_ordered_by_position_instead_of_paint_order() {
    assert_eq!(
        extract(&[b"BT /F1 12 Tf 30 600 Td (Last) Tj ET BT /F1 12 Tf 30 700 Td (First) Tj ET"]),
        "First\nLast"
    );
}

#[test]
fn page_boundaries_survive_and_empty_pages_do_not_erase_text() {
    assert_eq!(
        extract(&[
            b"BT /F1 12 Tf 30 700 Td (First page) Tj ET",
            b"",
            b"BT /F1 12 Tf 30 700 Td (Third page) Tj ET"
        ]),
        "First page\n\nThird page"
    );
}

#[test]
fn separate_text_runs_and_tj_word_spacing_are_reassembled() {
    assert_eq!(
        extract(&[b"BT /F1 12 Tf 30 700 Td [(Hello) -300 (world)] TJ ET"]),
        "Hello world"
    );
    assert_eq!(
        extract(&[b"BT /F1 12 Tf 61 700 Td (world) Tj ET BT /F1 12 Tf 30 700 Td (Hello) Tj ET"]),
        "Hello world"
    );
}

#[test]
fn raised_and_lowered_small_glyphs_keep_their_mathematical_bases() {
    let source = extract(&[b"BT /F1 12 Tf 30 700 Td (x) Tj /F1 8 Tf 6 6 Td (2) Tj /F1 12 Tf 7 -6 Td (+y) Tj /F1 8 Tf 15 6 Td (2) Tj /F1 12 Tf 6 -6 Td (=1) Tj ET"]);
    assert_eq!(source.replace(' ', ""), "x^{2}+y^{2}=1");
    let source = extract(&[
        b"BT /F1 12 Tf 30 700 Td (H) Tj /F1 8 Tf 9 -4 Td (2) Tj /F1 12 Tf 5 4 Td (O) Tj ET",
    ]);
    assert_eq!(source.replace(' ', ""), "H_{2}O");
    let source = extract(&[b"BT /F1 12 Tf 30 700 Td (x) Tj /F1 8 Tf 6 6 Td (10) Tj ET"]);
    assert_eq!(source.replace(' ', ""), "x^{10}");
}

#[test]
fn nearby_small_print_and_regular_lines_remain_separate() {
    assert_eq!(extract(&[b"BT /F1 12 Tf 30 700 Td (Normal prose) Tj ET BT /F1 8 Tf 30 688 Td (Small print below) Tj ET BT /F1 12 Tf 30 670 Td (Next normal line) Tj ET"]), "Normal prose\nSmall print below\nNext normal line");
    assert_eq!(extract(&[b"BT /F1 12 Tf 30 700 Td (First line) Tj ET BT /F1 12 Tf 30 690 Td (Close second line) Tj ET"]), "First line\nClose second line");
}

#[test]
fn well_separated_prose_columns_are_read_down_each_column() {
    let pdf = b"BT /F1 12 Tf 30 700 Td (Left first sentence) Tj ET
        BT /F1 12 Tf 330 700 Td (Right first sentence) Tj ET
        BT /F1 12 Tf 30 680 Td (Left second sentence) Tj ET
        BT /F1 12 Tf 330 680 Td (Right second sentence) Tj ET
        BT /F1 12 Tf 30 660 Td (Left third sentence) Tj ET
        BT /F1 12 Tf 330 660 Td (Right third sentence) Tj ET";
    assert_eq!(
        extract(&[pdf]),
        "Left first sentence\nLeft second sentence\nLeft third sentence\n\nRight first sentence\nRight second sentence\nRight third sentence"
    );
}

#[test]
fn narrow_prose_gutters_preserve_columns_even_when_painted_column_by_column() {
    for gutter in [20, 40] {
        for heading in [false, true] {
            let mut stream = String::new();
            if heading {
                stream.push_str("BT /F1 16 Tf 30 750 Td (A heading spanning both columns of this article) Tj ET\n");
            }
            for (side, x) in [("Left", 30), ("Right", 270 + gutter)] {
                for row in 0..3 {
                    let y = 700 - row * 16;
                    stream.push_str(&format!(
                        "BT /F1 10 Tf {x} {y} Td ({side} column sentence number {row} ends here.) Tj ET\n"
                    ));
                }
            }
            let mut doc = fixture(&[stream.as_bytes()]);
            for object in doc.objects.values_mut() {
                if let Ok(dict) = object.as_dict_mut()
                    && dict.get(b"Type").ok().and_then(|o| o.as_name().ok()) == Some(b"Font")
                {
                    dict.set("BaseFont", "Courier");
                }
            }
            let body = ["Left", "Right"]
                .map(|side| {
                    (0..3)
                        .map(|row| format!("{side} column sentence number {row} ends here."))
                        .collect::<Vec<_>>()
                        .join("\n")
                })
                .join("\n\n");
            let expected = if heading {
                format!("A heading spanning both columns of this article\n\n{body}")
            } else {
                body
            };
            assert_eq!(
                document::extract("narrow-columns.pdf", &bytes(doc), &Limits::default()).unwrap(),
                expected,
                "gutter={gutter}, heading={heading}"
            );
        }
    }
}

#[test]
fn a_wide_word_space_without_repeated_columns_stays_on_one_line() {
    assert_eq!(
        extract(&[b"BT /F1 10 Tf 30 700 Td [(Hello) -2000 (world)] TJ ET"]),
        "Hello world"
    );
}

#[test]
fn mixed_font_sizes_and_small_baseline_offsets_keep_word_order() {
    for (left_size, right_size, right_x) in [(10, 12, 80), (20, 10, 95), (10, 20, 85)] {
        for right_y in [698.5, 700.0, 701.5] {
            let stream = format!(
                "BT /F1 {left_size} Tf 30 700 Td (Hello) Tj ET \
                 BT /F1 {right_size} Tf {right_x} {right_y} Td (world) Tj ET"
            );
            assert_eq!(
                extract(&[stream.as_bytes()]),
                "Hello world",
                "sizes={left_size}/{right_size}, right_y={right_y}"
            );
        }
    }
}

#[test]
fn a_spanning_heading_and_footer_do_not_merge_columns() {
    let stream = b"BT /F1 20 Tf 30 750 Td (A heading spanning the entire two-column article) Tj ET
        BT /F1 12 Tf 30 700 Td (Left first sentence) Tj ET
        BT /F1 12 Tf 330 700 Td (Right first sentence) Tj ET
        BT /F1 12 Tf 30 680 Td (Left second sentence) Tj ET
        BT /F1 12 Tf 330 680 Td (Right second sentence) Tj ET
        BT /F1 12 Tf 30 660 Td (Left third sentence) Tj ET
        BT /F1 12 Tf 330 660 Td (Right third sentence) Tj ET
        BT /F1 12 Tf 230 50 Td (Page 1 of 1) Tj ET";
    assert_eq!(
        extract(&[stream]),
        "A heading spanning the entire two-column article\n\nLeft first sentence\nLeft second sentence\nLeft third sentence\n\nRight first sentence\nRight second sentence\nRight third sentence\n\nPage 1 of 1"
    );
}

#[test]
fn spanning_section_headings_keep_each_column_block_in_reading_order() {
    let mut stream = String::new();
    let mut expected = Vec::new();
    for section in 0..3 {
        let y = 750 - section * 210;
        let title = format!("Section {section} heading across both prose columns");
        stream.push_str(&format!("BT /F1 20 Tf 30 {y} Td ({title}) Tj ET\n"));
        expected.push(title);
        for row in 0..3 {
            let y = y - 50 - row * 25;
            stream.push_str(&format!(
                "BT /F1 12 Tf 30 {y} Td (Left section {section} sentence {row}) Tj ET\n\
                 BT /F1 12 Tf 350 {y} Td (Right section {section} sentence {row}) Tj ET\n"
            ));
        }
        for side in ["Left", "Right"] {
            expected.push(
                (0..3)
                    .map(|row| format!("{side} section {section} sentence {row}"))
                    .collect::<Vec<_>>()
                    .join("\n"),
            );
        }
    }
    assert_eq!(extract(&[stream.as_bytes()]), expected.join("\n\n"));
}

fn with_raster_image(mut doc: Document) -> Document {
    let image = doc.add_object(Stream::new(
        dictionary! {
            "Type" => "XObject", "Subtype" => "Image", "Width" => 1000, "Height" => 400,
            "ColorSpace" => "DeviceGray", "BitsPerComponent" => 8,
        },
        vec![0; 1000 * 400],
    ));
    let parent = doc
        .get_object(doc.get_pages()[&1])
        .unwrap()
        .as_dict()
        .unwrap()
        .get(b"Parent")
        .unwrap()
        .as_reference()
        .unwrap();
    doc.get_object_mut(parent)
        .unwrap()
        .as_dict_mut()
        .unwrap()
        .get_mut(b"Resources")
        .unwrap()
        .as_dict_mut()
        .unwrap()
        .set("XObject", dictionary! {"Scan" => image});
    doc.compress();
    doc
}

#[test]
fn reportlab_mixed_scan_warns_for_the_rendered_image_size() {
    // ReportLab embeds this 1000x400 RGB image using ASCII85Decode + FlateDecode.
    // Its pixel size must not shrink the visible-page coverage calculation.
    let result = document::extract_with_warnings(
        "mixed.pdf",
        include_bytes!("fixtures/documents/pdf-mixed-scanned-pages.pdf"),
        &Limits::default(),
    )
    .unwrap();
    assert_eq!(
        result.text,
        "TEXT PAGE 1: required first paragraph.\n\nTEXT PAGE 3: required final paragraph."
    );
    assert_eq!(result.warnings, ["pdf_partial_text"]);
}

#[test]
fn mixed_scanned_pages_and_paragraphs_warn_once_without_losing_available_text() {
    let data = bytes(with_raster_image(fixture(&[
        b"BT /F1 12 Tf 30 700 Td (First page) Tj ET",
        b"q 500 0 0 600 50 100 cm /Scan Do Q",
        b"",
        b"BT /F1 12 Tf 30 700 Td (Selectable title) Tj ET q 500 0 0 200 50 300 cm /Scan Do Q",
        b"BT /F1 12 Tf 30 700 Td (Last page) Tj ET",
    ])));
    let result = document::extract_with_warnings("mixed.pdf", &data, &Limits::default()).unwrap();
    assert_eq!(result.text, "First page\n\nSelectable title\n\nLast page");
    assert_eq!(result.warnings, ["pdf_partial_text"]);
}

#[test]
fn blank_pages_small_logos_hidden_and_clipped_images_do_not_warn() {
    let data = bytes(with_raster_image(fixture(&[
        b"BT /F1 12 Tf 30 700 Td (Visible text) Tj ET q 20 0 0 20 30 30 cm /Scan Do Q",
        b"",
        b"q /Hidden gs 500 0 0 600 50 100 cm /Scan Do Q",
        b"q 500 0 0 600 -1000 -1000 cm /Scan Do Q",
        b"q 0 0 20 20 re W n 500 0 0 600 0 0 cm /Scan Do Q",
    ])));
    let result = document::extract_with_warnings("text.pdf", &data, &Limits::default()).unwrap();
    assert_eq!(result.text, "Visible text");
    assert!(result.warnings.is_empty());
}

#[test]
fn tiled_scanned_regions_warn_like_a_single_image() {
    for columns in [1, 10] {
        let mut stream = String::from("BT /F1 12 Tf 30 750 Td (Available heading) Tj ET\n");
        for row in 0..30 {
            for column in 0..columns {
                let width = 500 / columns;
                let x = 50 + column * width;
                let y = 100 + row * 20;
                stream.push_str(&format!("q {width} 0 0 20 {x} {y} cm /Scan Do Q\n"));
            }
        }
        let data = bytes(with_raster_image(fixture(&[stream.as_bytes()])));
        let result =
            document::extract_with_warnings("tiled.pdf", &data, &Limits::default()).unwrap();
        assert_eq!(result.text, "Available heading");
        assert_eq!(result.warnings, ["pdf_partial_text"]);
    }
}

#[test]
fn overlapping_repeated_and_clipped_image_tiles_count_only_visible_union() {
    let text = "BT /F1 12 Tf 30 750 Td (Visible text) Tj ET\n";
    // Each source image is below 5%; their sum exceeds 5%, but their union is 4%.
    let overlapping = format!(
        "{text}{}",
        "q 100 0 0 160 50 100 cm /Scan Do Q\nq 100 0 0 160 70 100 cm /Scan Do Q\n".repeat(30)
    );
    // A larger tiled scan is clipped to a small logo-sized rectangle.
    let mut clipped = format!("{text}q 50 100 20 20 re W n\n");
    for row in 0..30 {
        let y = 100 + row * 20;
        clipped.push_str(&format!("q 500 0 0 20 50 {y} cm /Scan Do Q\n"));
    }
    clipped.push_str("Q\n");
    // Small logos on different pages must not accumulate across page boundaries.
    let per_page = format!("{text}q 100 0 0 160 50 100 cm /Scan Do Q\n");
    for streams in [
        vec![overlapping.as_bytes()],
        vec![clipped.as_bytes()],
        vec![per_page.as_bytes(), per_page.as_bytes()],
    ] {
        let data = bytes(with_raster_image(fixture(&streams)));
        let result =
            document::extract_with_warnings("logos.pdf", &data, &Limits::default()).unwrap();
        assert!(result.warnings.is_empty());
    }
    // Overlapping sub-threshold images still warn once their union exceeds 5%.
    let visible =
        format!("{text}q 100 0 0 160 50 100 cm /Scan Do Q\nq 100 0 0 160 120 100 cm /Scan Do Q\n");
    let data = bytes(with_raster_image(fixture(&[visible.as_bytes()])));
    let result = document::extract_with_warnings("overlap.pdf", &data, &Limits::default()).unwrap();
    assert_eq!(result.warnings, ["pdf_partial_text"]);
}

#[test]
fn entirely_scanned_documents_still_return_no_document_text() {
    let data = bytes(with_raster_image(fixture(&[
        b"q 500 0 0 600 50 100 cm /Scan Do Q",
    ])));
    assert_eq!(
        document::extract_with_warnings("scan.pdf", &data, &Limits::default())
            .unwrap_err()
            .code,
        "no_document_text"
    );
}

#[test]
fn password_protected_documents_report_encryption() {
    use lopdf::{EncryptionState, EncryptionVersion, Object, Permissions};
    let mut doc = fixture(&[b"BT /F1 12 Tf 30 700 Td (Secret) Tj ET"]);
    doc.trailer.set(
        "ID",
        vec![
            Object::string_literal("document-id"),
            Object::string_literal("document-id"),
        ],
    );
    let state = EncryptionState::try_from(EncryptionVersion::V2 {
        document: &doc,
        owner_password: "owner",
        user_password: "reader",
        key_length: 128,
        permissions: Permissions::all(),
    })
    .unwrap();
    doc.encrypt(&state).unwrap();
    assert_eq!(
        document::extract("encrypted.pdf", &bytes(doc), &Limits::default())
            .unwrap_err()
            .code,
        "encrypted_pdf"
    );
}

#[test]
fn owner_restrictions_without_an_open_password_do_not_block_import() {
    use lopdf::{EncryptionState, EncryptionVersion, Object, Permissions};
    let mut doc = fixture(&[b"BT /F1 12 Tf 30 700 Td (Public text) Tj ET"]);
    doc.trailer.set(
        "ID",
        vec![
            Object::string_literal("document-id"),
            Object::string_literal("document-id"),
        ],
    );
    let state = EncryptionState::try_from(EncryptionVersion::V2 {
        document: &doc,
        owner_password: "owner",
        user_password: "",
        key_length: 128,
        permissions: Permissions::COPYABLE,
    })
    .unwrap();
    doc.encrypt(&state).unwrap();
    assert_eq!(
        document::extract("public.pdf", &bytes(doc), &Limits::default()).unwrap(),
        "Public text"
    );
}

#[test]
fn excessive_drawing_operations_and_decompressed_streams_are_limited() {
    let stream = b"q Q\n".repeat(100_001);
    let mut doc = fixture(&[&stream]);
    doc.compress();
    let data = bytes(doc);
    assert_eq!(
        document::extract("operations.pdf", &data, &Limits::default())
            .unwrap_err()
            .code,
        "archive_limit"
    );
    let mut doc = fixture(&[b"BT /F1 12 Tf 30 700 Td (Compressed content) Tj ET"]);
    doc.compress();
    let data = bytes(doc);
    assert_eq!(
        document::extract("compressed.pdf", &data, &Limits::default()).unwrap(),
        "Compressed content"
    );
    assert_eq!(
        document::extract(
            "compressed.pdf",
            &data,
            &Limits {
                max_archive_bytes: 12,
                ..Limits::default()
            }
        )
        .unwrap_err()
        .code,
        "archive_limit"
    );
}

#[test]
fn short_table_cells_keep_row_order() {
    assert_eq!(
        extract(&[
            b"BT /F1 12 Tf 30 700 Td (A1) Tj ET BT /F1 12 Tf 330 700 Td (B1) Tj ET
        BT /F1 12 Tf 30 680 Td (A2) Tj ET BT /F1 12 Tf 330 680 Td (B2) Tj ET
        BT /F1 12 Tf 30 660 Td (A3) Tj ET BT /F1 12 Tf 330 660 Td (B3) Tj ET"
        ]),
        "A1\nB1\nA2\nB2\nA3\nB3"
    );
}

#[test]
fn ruled_tables_keep_long_cells_in_row_order() {
    let stream = b"30 710 m 560 710 l 30 690 m 560 690 l 30 670 m 560 670 l 30 650 m 560 650 l
        30 650 m 30 710 l 300 650 m 300 710 l 560 650 m 560 710 l S
        BT /F1 12 Tf 40 700 Td (Row one first cell) Tj ET
        BT /F1 12 Tf 330 700 Td (Row one second cell) Tj ET
        BT /F1 12 Tf 40 680 Td (Row two first cell) Tj ET
        BT /F1 12 Tf 330 680 Td (Row two second cell) Tj ET
        BT /F1 12 Tf 40 660 Td (Row three first cell) Tj ET
        BT /F1 12 Tf 330 660 Td (Row three second cell) Tj ET";
    assert_eq!(
        extract(&[stream]),
        "Row one first cell\nRow one second cell\nRow two first cell\nRow two second cell\nRow three first cell\nRow three second cell"
    );
}

#[test]
fn a_small_ruled_table_only_blocks_its_own_column_gutter() {
    let stream = b"BT /F1 18 Tf 30 750 Td (A heading across the two columns of lab notes) Tj ET
        BT /F1 12 Tf 30 700 Td (Left first sentence) Tj ET
        BT /F1 12 Tf 330 700 Td (Right first sentence) Tj ET
        BT /F1 12 Tf 30 680 Td (Left second sentence) Tj ET
        BT /F1 12 Tf 330 680 Td (Right second sentence) Tj ET
        BT /F1 12 Tf 30 660 Td (Left third sentence) Tj ET
        BT /F1 12 Tf 330 660 Td (Right third sentence) Tj ET
        320 640 m 560 640 l 320 620 m 560 620 l 320 600 m 560 600 l 320 580 m 560 580 l
        320 580 m 320 640 l 440 580 m 440 640 l 560 580 m 560 640 l S
        BT /F1 12 Tf 330 630 Td (Mass) Tj ET BT /F1 12 Tf 460 630 Td (Time) Tj ET
        BT /F1 12 Tf 330 610 Td (0.10) Tj ET BT /F1 12 Tf 460 610 Td (6.30) Tj ET
        BT /F1 12 Tf 330 590 Td (0.20) Tj ET BT /F1 12 Tf 460 590 Td (8.92) Tj ET
        BT /F1 12 Tf 30 610 Td (Left beside the table) Tj ET
        BT /F1 12 Tf 30 560 Td (Left final sentence) Tj ET
        BT /F1 12 Tf 330 560 Td (Right final sentence) Tj ET";
    let text = extract(&[stream]);
    let mut cursor = 0;
    for expected in [
        "Left first",
        "Left second",
        "Left third",
        "Left beside",
        "Left final",
        "Right first",
        "Right second",
        "Right third",
        "Mass",
        "Time",
        "0.10",
        "6.30",
        "0.20",
        "8.92",
        "Right final",
    ] {
        let at = text[cursor..]
            .find(expected)
            .unwrap_or_else(|| panic!("missing/out-of-order {expected}: {text}"));
        cursor += at + expected.len();
    }
}

#[test]
fn overprinted_glyphs_are_deduplicated_but_repeated_lines_remain() {
    assert_eq!(
        extract(&[b"BT /F1 12 Tf 30 700 Td (Repeated) Tj ET
        BT /F1 12 Tf 30 700 Td (Repeated) Tj ET
        BT /F1 12 Tf 30 680 Td (Repeated) Tj ET"]),
        "Repeated\nRepeated"
    );
}

#[test]
fn invisible_ocr_text_is_kept_while_transparent_and_off_page_text_is_ignored() {
    assert_eq!(
        extract(&[b"BT /F1 12 Tf 3 Tr 30 700 Td (OCR layer) Tj ET
        q /Hidden gs BT /F1 12 Tf 0 Tr 30 680 Td (Hidden) Tj ET Q
        BT /F1 12 Tf 0 Tr -1000 600 Td (Outside page) Tj ET"]),
        "OCR layer"
    );
}

#[test]
fn rotated_pages_and_rotated_text_keep_character_order() {
    for rotation in [0, 90, 180, 270] {
        let mut doc = fixture(&[b"BT /F1 12 Tf 30 700 Td (Rotated page) Tj ET"]);
        let id = doc.page_iter().next().unwrap();
        doc.get_object_mut(id)
            .unwrap()
            .as_dict_mut()
            .unwrap()
            .set("Rotate", rotation);
        assert_eq!(
            document::extract("rotated.pdf", &bytes(doc), &Limits::default()).unwrap(),
            "Rotated page"
        );
    }
    assert_eq!(
        extract(&[b"BT /F1 12 Tf 0 1 -1 0 100 100 Tm (Rotated text) Tj ET"]),
        "Rotated text"
    );
}

#[test]
fn unicode_cmaps_preserve_cjk_ligatures_and_non_bmp_characters() {
    let mut doc = fixture(&[
        b"BT /F1 12 Tf 30 700 Td (ABC) Tj ET",
        b"BT /F1 12 Tf 30 700 Td [(A) -300 (D)] TJ ET",
    ]);
    let cmap = doc.add_object(Stream::new(dictionary! {}, b"/CIDInit /ProcSet findresource begin 12 dict begin begincmap /CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def /CMapName /Test def /CMapType 2 def 1 begincodespacerange <00> <FF> endcodespacerange 4 beginbfchar <41> <4E2D> <42> <00660069> <43> <D83DDE00> <44> <6587> endbfchar endcmap CMapName currentdict /CMap defineresource pop end end".to_vec()));
    for object in doc.objects.values_mut() {
        if let Ok(dict) = object.as_dict_mut()
            && dict.get(b"Type").ok().and_then(|o| o.as_name().ok()) == Some(b"Font")
        {
            dict.set("ToUnicode", cmap);
        }
    }
    assert_eq!(
        document::extract("unicode.pdf", &bytes(doc), &Limits::default()).unwrap(),
        "中fi😀\n\n中文"
    );
}

#[test]
fn nested_form_xobjects_contribute_text() {
    let mut doc = fixture(&[b"/Form1 Do"]);
    let form = doc.add_object(Stream::new(dictionary! {
        "Type" => "XObject", "Subtype" => "Form", "BBox" => vec![0.into(), 0.into(), 600.into(), 800.into()],
    }, b"BT /F1 12 Tf 30 700 Td (Text in a form) Tj ET".to_vec()));
    let pages = doc.get_pages();
    let page = doc
        .get_object_mut(*pages.get(&1).unwrap())
        .unwrap()
        .as_dict_mut()
        .unwrap();
    let parent = page.get(b"Parent").unwrap().as_reference().unwrap();
    let resources = doc
        .get_object_mut(parent)
        .unwrap()
        .as_dict_mut()
        .unwrap()
        .get_mut(b"Resources")
        .unwrap()
        .as_dict_mut()
        .unwrap();
    resources.set("XObject", dictionary! {"Form1" => form});
    assert_eq!(
        document::extract("form.pdf", &bytes(doc), &Limits::default()).unwrap(),
        "Text in a form"
    );
}

fn add_form(mut doc: Document, content: Vec<u8>) -> Document {
    let form = doc.add_object(Stream::new(dictionary! {
        "Type" => "XObject", "Subtype" => "Form", "BBox" => vec![0.into(), 0.into(), 600.into(), 800.into()],
    }, content));
    let page_id = doc.get_pages()[&1];
    let parent = doc
        .get_object(page_id)
        .unwrap()
        .as_dict()
        .unwrap()
        .get(b"Parent")
        .unwrap()
        .as_reference()
        .unwrap();
    doc.get_object_mut(parent)
        .unwrap()
        .as_dict_mut()
        .unwrap()
        .get_mut(b"Resources")
        .unwrap()
        .as_dict_mut()
        .unwrap()
        .set("XObject", dictionary! {"Form1" => form});
    doc
}

#[test]
fn form_operations_share_the_page_budget_including_repeated_calls() {
    for (page, repetitions) in [
        (b"/Form1 Do".as_slice(), 100_001),
        (b"/Form1 Do /Form1 Do".as_slice(), 50_000),
    ] {
        let doc = add_form(fixture(&[page]), b"q Q\n".repeat(repetitions));
        assert_eq!(
            document::extract("form.pdf", &bytes(doc), &Limits::default())
                .unwrap_err()
                .code,
            "archive_limit"
        );
    }
}

#[test]
fn compressed_form_bytes_and_recursive_references_are_bounded() {
    let mut doc = add_form(fixture(&[b"/Form1 Do"]), b"q Q\n".repeat(100));
    doc.compress();
    assert_eq!(
        document::extract(
            "form.pdf",
            &bytes(doc),
            &Limits {
                max_archive_bytes: 128,
                ..Limits::default()
            }
        )
        .unwrap_err()
        .code,
        "archive_limit"
    );
    let doc = add_form(fixture(&[b"/Form1 Do"]), b"/Form1 Do".to_vec());
    assert_eq!(
        document::extract("cycle.pdf", &bytes(doc), &Limits::default())
            .unwrap_err()
            .code,
        "archive_limit"
    );
}

#[test]
fn nested_forms_resolve_their_own_resources_before_counting_operations() {
    let mut doc = add_form(fixture(&[b"/Form1 Do"]), b"/Nested Do".to_vec());
    let inner = doc.add_object(Stream::new(dictionary! {
        "Type" => "XObject", "Subtype" => "Form", "BBox" => vec![0.into(), 0.into(), 600.into(), 800.into()],
    }, b"q Q\n".repeat(100_001)));
    for object in doc.objects.values_mut() {
        if let Ok(stream) = object.as_stream_mut()
            && stream.content == b"/Nested Do"
        {
            stream.dict.set(
                "Resources",
                dictionary! {"XObject" => dictionary! {"Nested" => inner}},
            );
        }
    }
    assert_eq!(
        document::extract("nested.pdf", &bytes(doc), &Limits::default())
            .unwrap_err()
            .code,
        "archive_limit"
    );
}

#[test]
fn unused_forms_are_not_interpreted_and_reused_form_bytes_are_not_double_counted() {
    let text = b"BT /F1 12 Tf 30 700 Td (Visible text) Tj ET";
    let doc = add_form(fixture(&[text]), b"q Q\n".repeat(100_001));
    assert_eq!(
        document::extract("unused.pdf", &bytes(doc), &Limits::default()).unwrap(),
        "Visible text"
    );
    let page = b"/Form1 Do /Form1 Do";
    let doc = add_form(fixture(&[page]), text.to_vec());
    assert_eq!(
        document::extract(
            "reused.pdf",
            &bytes(doc),
            &Limits {
                max_archive_bytes: (page.len() + text.len()) as u64,
                ..Limits::default()
            }
        )
        .unwrap(),
        "Visible text"
    );
}

#[test]
fn blank_and_graphics_only_documents_return_actionable_error() {
    for content in [b"".as_slice(), b"0 0 100 100 re f"] {
        let error = document::extract("scan.pdf", &bytes(fixture(&[content])), &Limits::default())
            .unwrap_err();
        assert_eq!(error.code, "no_document_text");
        assert!(error.message.contains("OCR"));
    }
}

#[test]
fn malformed_pdf_is_rejected_without_panicking() {
    for data in [
        b"not a PDF".as_slice(),
        b"%PDF-1.7\n1 0 obj << /Type /Catalog >> endobj\n%%EOF",
    ] {
        assert_eq!(
            document::extract("broken.pdf", data, &Limits::default())
                .unwrap_err()
                .code,
            "invalid_document"
        );
    }
}

#[test]
fn page_content_and_text_limits_apply_to_the_entire_document() {
    let data = bytes(fixture(&[
        b"BT /F1 12 Tf 30 700 Td (AB) Tj ET",
        b"BT /F1 12 Tf 30 700 Td (CD) Tj ET",
    ]));
    for (limits, expected) in [
        (
            Limits {
                max_pages: 1,
                ..Limits::default()
            },
            "page_limit",
        ),
        (
            Limits {
                max_archive_bytes: 40,
                ..Limits::default()
            },
            "archive_limit",
        ),
        (
            Limits {
                max_text_chars: 5,
                ..Limits::default()
            },
            "text_limit",
        ),
        (
            Limits {
                max_file_bytes: 5,
                ..Limits::default()
            },
            "upload_limit",
        ),
    ] {
        assert_eq!(
            document::extract("limits.pdf", &data, &limits)
                .unwrap_err()
                .code,
            expected
        );
    }
    assert_eq!(
        document::extract(
            "limits.pdf",
            &data,
            &Limits {
                max_text_chars: 6,
                ..Limits::default()
            }
        )
        .unwrap(),
        "AB\n\nCD"
    );
}
