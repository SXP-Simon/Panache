use handwriting_core::{
    document, export, imaging,
    text::{self, Node},
    *,
};
use image::{DynamicImage, GrayImage, Luma, Rgba, RgbaImage};
use std::{
    collections::HashMap,
    io::{Cursor, Write},
    path::PathBuf,
};
fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}
fn request(text: &str) -> RenderRequest {
    static FONT: std::sync::OnceLock<std::sync::Arc<fontdue::Font>> = std::sync::OnceLock::new();
    let font = FONT
        .get_or_init(|| {
            FontBook::load(&std::fs::read(root().join("assets/font_assets/霞鹜文楷.ttf")).unwrap())
                .unwrap()
        })
        .clone();
    RenderRequest {
        text: text.into(),
        fonts: FontBook::from_fonts(font, vec![]),
        background: None,
        extra_backgrounds: Vec::new(),
        limits: Limits::default(),
        params: Parameters {
            font_size: 24.,
            line_spacing: 36.,
            width: Some(240),
            height: Some(180),
            left_margin: 10.,
            right_margin: 10.,
            top_margin: 10.,
            bottom_margin: 10.,
            font_size_sigma: 0.,
            word_spacing_sigma: 0.,
            line_spacing_sigma: 0.,
            perturb_x_sigma: 0.,
            perturb_y_sigma: 0.,
            perturb_theta_sigma: 0.,
            ink_depth_sigma: 0.,
            strikethrough_probability: 0.,
            ..Parameters::default()
        },
    }
}
fn pages(r: &RenderRequest) -> Vec<RgbaImage> {
    let mut pages = Vec::new();
    render(r, &Cancellation::default(), |_, im| {
        pages.push(im);
        Ok(())
    })
    .unwrap();
    pages
}
#[test]
fn manual_page_breaks_and_single_preview() {
    let mut r = request("---\n第一页\r\n---\r\n第二页\n-----\n第三页\n---");
    assert_eq!(pages(&r).len(), 3);
    r.params.full_preview = false;
    assert_eq!(pages(&r).len(), 1);
}
#[test]
fn deterministic_seed_and_variation() {
    let mut r = request("手写测试 Hello world");
    r.params.perturb_x_sigma = 2.;
    r.params.perturb_theta_sigma = 0.07;
    r.params.font_size_sigma = 1.;
    let a = pages(&r);
    assert_eq!(a, pages(&r));
    r.params.seed = 12;
    assert_ne!(a, pages(&r));
}
#[test]
fn cancelled_and_limits_are_explicit() {
    let r = request("测试");
    let token = Cancellation::default();
    token.cancel();
    assert_eq!(
        render(&r, &token, |_, _| Ok(())).unwrap_err().code,
        "cancelled"
    );
    let mut r = r;
    r.limits.max_pixels = 10;
    assert_eq!(
        render(&r, &Cancellation::default(), |_, _| Ok(()))
            .unwrap_err()
            .code,
        "image_limit"
    );
    r.limits = Limits::default();
    r.text = "正文\n---\n第二页".into();
    r.limits.max_pages = 1;
    assert_eq!(
        render(&r, &Cancellation::default(), |_, _| Ok(()))
            .unwrap_err()
            .code,
        "page_limit"
    );
}
#[test]
fn background_and_fill_are_used() {
    let mut r = request("测试");
    r.params.width = None;
    r.params.height = None;
    r.params.fill = [200, 0, 0, 255];
    r.background =
        Some(export::png(&RgbaImage::from_pixel(240, 180, Rgba([245, 235, 210, 255]))).unwrap());
    let p = pages(&r);
    assert_eq!(p[0][(0, 0)], Rgba([245, 235, 210, 255]));
    assert!(p[0].pixels().any(|p| p[0] == 200 && p[1] == 0));
}
#[test]
fn alignment_and_negative_spacing_do_not_wrap() {
    let mut r = request(">>> July 27, 2026");
    r.params.word_spacing = -4.;
    assert_eq!(pages(&r).len(), 1);
    let p = pages(&r);
    let left = p[0]
        .enumerate_pixels()
        .filter(|(_, _, p)| p[0] < 128)
        .map(|(x, _, _)| x)
        .min()
        .unwrap();
    assert!(left > 10);
}
#[test]
fn formula_nodes_and_marker_boundaries() {
    let n = text::parse("(A+B)/(c) √(x+1) \\sqrt[3]{y} 1/2 ½");
    assert_eq!(
        n.iter().filter(|n| matches!(n, Node::Fraction(..))).count(),
        3
    );
    assert_eq!(
        n.iter().filter(|n| matches!(n, Node::Radical(..))).count(),
        2
    );
    let r = request("1/2 √(x) ∑ ≤ ≥");
    assert!(pages(&r)[0].pixels().any(|p| p[0] < 128));
    assert!(
        !text::parse("正文---仍在本页\n--\n---后有正文")
            .iter()
            .any(|n| matches!(n, Node::Break))
    );
    assert_eq!(
        text::normalize("hello world\n中文 文本", true),
        "hello  world\n中文 文本"
    );
}
#[test]
fn png_export_matches_the_generic_writer_byte_for_byte() {
    // Include alpha, odd dimensions and unused trailing storage in the pixel buffer.
    let image = RgbaImage::from_raw(7, 9, (0..=255).collect()).unwrap();
    let mut expected = Cursor::new(Vec::new());
    image
        .write_to(&mut expected, image::ImageFormat::Png)
        .unwrap();
    assert_eq!(export::png(&image).unwrap(), expected.into_inner());
}
#[test]
fn exports_are_valid_and_keep_page_geometry() {
    let image = pages(&request("导出")).remove(0);
    let mut pdf = export::PdfExport::new();
    pdf.add(&image).unwrap();
    pdf.add(&image).unwrap();
    let bytes = pdf.finish();
    assert!(bytes.starts_with(b"%PDF-"));
    assert!(String::from_utf8_lossy(&bytes).contains("/MediaBox [0 0 240 180]"));
    assert_eq!(export::PDF_JPEG_QUALITY, 75);
    let mut zip = export::ZipExport::new(Cursor::new(Vec::new()));
    zip.add(0, &image).unwrap();
    zip.add(1, &image).unwrap();
    let data = zip.finish().unwrap().into_inner();
    let mut archive = zip::ZipArchive::new(Cursor::new(data)).unwrap();
    assert_eq!(archive.len(), 2);
    assert_eq!(archive.by_index(1).unwrap().name().unwrap(), "1.png");
}
#[test]
fn identify_real_line_spacing_blank_and_tilt() {
    let mut page = GrayImage::from_pixel(800, 1000, Luma([255]));
    for y in (80..920).step_by(70) {
        for yy in y..=y + 8 {
            for x in 60..=740 {
                page[(x, yy)] = Luma([15]);
            }
        }
    }
    let result = imaging::identify(&DynamicImage::ImageLuma8(page.clone())).unwrap();
    assert!((result.line_spacing as i32 - 70).abs() <= 4);
    assert!((result.margin_left as i32 - 60).abs() <= 4);
    assert!((result.margin_bottom as i32 - 146).abs() <= 4);
    let tilted = imageproc::geometric_transformations::rotate_about_center(
        &page,
        3f32.to_radians(),
        imageproc::geometric_transformations::Interpolation::Bilinear,
        imageproc::geometric_transformations::Border::Constant(Luma([255])),
    );
    assert!(
        (imaging::identify(&DynamicImage::ImageLuma8(tilted))
            .unwrap()
            .line_spacing as i32
            - 70)
            .abs()
            <= 4
    );
    assert_eq!(
        imaging::identify(&DynamicImage::ImageLuma8(GrayImage::from_pixel(
            80,
            100,
            Luma([255])
        )))
        .unwrap_err()
        .code,
        "identification_unreliable"
    );
}
#[test]
fn inline_image_scale_and_transparent_filter() {
    use base64::{Engine, engine::general_purpose::STANDARD};
    let mut image = RgbaImage::from_pixel(80, 60, Rgba([255, 255, 255, 255]));
    for x in 10..70 {
        image[(x, 30)] = Rgba([0, 0, 0, 255]);
    }
    let filter = imaging::handdrawn(
        &DynamicImage::ImageRgba8(image.clone()),
        1,
        &Cancellation::default(),
    )
    .unwrap();
    assert_eq!(filter[(0, 0)][3], 0);
    assert!(filter.pixels().any(|p| p[3] > 0));
    let mut r = request(&format!(
        "正文\n![插图|50%](data:image/png;base64,{})\n结尾",
        STANDARD.encode(export::png(&image).unwrap())
    ));
    r.params.height = Some(400);
    assert_eq!(pages(&r).len(), 1);
    assert_eq!(imaging::scale("插图|200%"), 2.);
    assert_eq!(imaging::fit(&image, 30, 30, 2.).width(), 30);
}
#[test]
fn full_page_illustration_paginates_and_half_scale_leaves_room_for_text() {
    use base64::{Engine, engine::general_purpose::STANDARD};
    let mut image = RgbaImage::new(1000, 800);
    for x in 100..900 {
        for y in 390..410 {
            image[(x, y)] = Rgba([0, 0, 0, 255]);
        }
    }
    let data = STANDARD.encode(export::png(&image).unwrap());
    let full = request(&format!("![图|100%](data:image/png;base64,{data})\n结尾"));
    let half = request(&format!("![图|50%](data:image/png;base64,{data})\n结尾"));
    assert_eq!(pages(&full).len(), 2);
    assert_eq!(pages(&half).len(), 1);
}
#[test]
fn illustration_keeps_selected_pen_when_text_is_rendered_as_an_ink_layer() {
    use base64::{Engine, engine::general_purpose::STANDARD};
    let image = RgbaImage::from_fn(80, 40, |x, y| {
        if (10..65).contains(&x) && (15..20).contains(&y) {
            Rgba([0, 0, 0, 255])
        } else {
            Rgba([255; 4])
        }
    });
    let data = STANDARD.encode(export::png(&image).unwrap());
    let mut r = request(&format!("![diagram](data:image/png;base64,{data})"));
    r.params.ink_layers = true;
    r.params.fill = [150, 20, 40, 255];
    r.params.ink_opacity = 75;
    r.params.illustration_uses_pen = true;
    for fine in [false, true] {
        r.params.fine_edit = fine;
        assert!(
            pages(&r)[0]
                .pixels()
                .any(|p| p[0].saturating_sub(p[1]) > 40)
        );
    }
}

fn docx_bytes(xml: &str) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file(
        "word/document.xml",
        zip::write::SimpleFileOptions::default(),
    )
    .unwrap();
    zip.write_all(xml.as_bytes()).unwrap();
    zip.finish().unwrap().into_inner()
}

#[test]
fn document_order_math_entities_and_spans() {
    let bytes = docx_bytes(
        r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"
                       xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math">
            <w:body>
                <w:p><w:r><w:t>正文 &amp; </w:t><w:tab/><w:t>结尾</w:t></w:r>
                    <m:oMath><m:r><m:t>x&#178;</m:t></m:r></m:oMath></w:p>
                <w:tbl>
                    <w:tr>
                        <w:tc><w:tcPr><w:gridSpan w:val="2"/></w:tcPr>
                            <w:p><w:r><w:t>单元格</w:t></w:r></w:p></w:tc>
                        <w:tc><w:tcPr><w:vMerge w:val="restart"/></w:tcPr>
                            <w:p><w:r><w:t> 上 </w:t></w:r></w:p></w:tc>
                    </w:tr>
                    <w:tr>
                        <w:tc><w:tcPr><w:gridSpan w:val="2"/></w:tcPr>
                            <w:p><w:r><w:t>下</w:t></w:r></w:p></w:tc>
                        <w:tc><w:tcPr><w:vMerge/></w:tcPr></w:tc>
                    </w:tr>
                </w:tbl>
                <w:p><w:r><w:t>尾段</w:t></w:r></w:p>
            </w:body>
        </w:document>"#,
    );
    assert_eq!(
        document::extract("test.docx", &bytes, &Limits::default()).unwrap(),
        "正文 & \t结尾x²\n单元格\t单元格\t上\n下\t下\t上\n尾段"
    );
    let limited = Limits {
        max_archive_bytes: 10,
        ..Limits::default()
    };
    assert_eq!(
        document::extract("t.docx", &bytes, &limited)
            .unwrap_err()
            .code,
        "archive_limit"
    );
    assert_eq!(
        document::extract("t.doc", b"", &Limits::default())
            .unwrap_err()
            .code,
        "unsupported_document"
    );
}
#[test]
fn expanded_docx_cell_hits_budget_before_later_xml_error() {
    let bytes = docx_bytes(
        r#"<w:document xmlns:w="http://purl.oclc.org/ooxml/wordprocessingml/main">
            <w:tbl><w:tr><w:tc><w:gridSpan w:val="5"/>
                <w:p><w:t>x</w:t></w:p></w:tc></w:tr></w:tbl>
            <w:p><w:t>&unknown;</w:t></w:p>
        </w:document>"#,
    );
    for (max_text_chars, code, message) in [
        (2, "text_limit", "表格文本过长"),
        (10, "invalid_document", "不支持 XML 实体"),
    ] {
        let limits = Limits {
            max_text_chars,
            ..Limits::default()
        };
        let error = document::extract("test.docx", &bytes, &limits).unwrap_err();
        assert_eq!((error.code, error.message.as_str()), (code, message));
    }
}

#[test]
fn form_validation_rejects_nan_and_conflicting_geometry() {
    let mut f = HashMap::from([("font_size".into(), "NaN".into())]);
    let p = Parameters::from_form(&f).unwrap();
    assert!(p.validate(800, 1000, &Limits::default()).is_err());
    f.insert("font_size".into(), "32".into());
    f.insert("fill".into(), "(10,20,30,255)".into());
    assert_eq!(Parameters::from_form(&f).unwrap().fill, [10, 20, 30, 255]);
}
#[test]
fn all_default_fonts_load_and_render() {
    let mut r = request("中文 English，。123");
    for file in std::fs::read_dir(root().join("assets/font_assets")).unwrap() {
        let file = file.unwrap();
        if file.path().extension().is_some_and(|e| e == "ttf") {
            r.fonts = FontBook::new(&std::fs::read(file.path()).unwrap(), &[]).unwrap();
            assert!(
                pages(&r)[0].pixels().any(|p| p[0] < 128),
                "{:?}",
                file.path()
            );
        }
    }
}

#[test]
fn unmatched_brackets_are_literal_and_strikethrough_advances() {
    let input = "(".repeat(100_000);
    assert_eq!(text::parse(&input).len(), 100_000);
    assert_eq!(text::parse(&"![".repeat(50_000)).len(), 100_000);
    let r = request("A");
    let plain = pages(&r);
    let mut crossed = request("A");
    crossed.params.strikethrough_probability = 1.;
    let crossed = pages(&crossed);
    let rightmost = |im: &RgbaImage| {
        im.enumerate_pixels()
            .filter(|(_, _, p)| p[0] < 128)
            .map(|(x, _, _)| x)
            .max()
            .unwrap()
    };
    assert!(rightmost(&crossed[0]) > rightmost(&plain[0]) + 10);
}

#[test]
fn pdf_text_import_reads_real_content_and_obeys_text_limit() {
    use pdf_writer::{Content, Finish, Name, Pdf, Rect, Ref, Str};
    let mut pdf = Pdf::new();
    let (catalog, tree, page, font, stream) = (
        Ref::new(1),
        Ref::new(2),
        Ref::new(3),
        Ref::new(4),
        Ref::new(5),
    );
    pdf.catalog(catalog).pages(tree);
    pdf.pages(tree).kids([page]).count(1);
    let mut p = pdf.page(page);
    p.parent(tree)
        .media_box(Rect::new(0., 0., 240., 180.))
        .contents(stream);
    p.resources().fonts().pair(Name(b"F1"), font);
    p.finish();
    pdf.type1_font(font).base_font(Name(b"Helvetica"));
    let mut content = Content::new();
    content.begin_text();
    content.set_font(Name(b"F1"), 12.);
    content.next_line(20., 140.);
    content.show(Str(b"Hello PDF import"));
    content.end_text();
    pdf.stream(stream, &content.finish());
    let bytes = pdf.finish();
    assert!(
        document::extract("test.pdf", &bytes, &Limits::default())
            .unwrap()
            .contains("Hello PDF import")
    );
    let limits = Limits {
        max_text_chars: 2,
        ..Limits::default()
    };
    assert_eq!(
        document::extract("test.pdf", &bytes, &limits)
            .unwrap_err()
            .code,
        "text_limit"
    );
}

#[path = "support/images.rs"]
mod image_support;
#[test]
fn photo_payload_is_not_counted_as_body_text_or_formula_indices() {
    let doc = image_support::image_document();
    let mut r = request(&doc);
    r.limits.max_text_chars = 100;
    r.params.full_preview = true;
    assert_eq!(pages(&r).len(), 2);
    let nodes = text::parse(&doc);
    assert!(nodes.len() < 20);
    assert!(
        nodes
            .iter()
            .any(|n| matches!(n, Node::Image { data, .. } if data.len() > 100_000))
    );
}

#[test]
fn image_compaction_preserves_literal_protection_order_and_original_marker_data() {
    let image = "![图](data:image/png;base64,AAAA)";
    let literal = format!("`{image}` https://example.com/{image}\n```\n{image}\n```\n");
    let fake = "![占位](data:image/handwriting-inline;base64,0)";
    let document = format!("{literal}{fake} {image} ½ {image}");
    let nodes = text::parse(&document);
    let images: Vec<_> = nodes
        .iter()
        .filter_map(|n| match n {
            Node::Image { data, .. } => Some(data.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(
        images,
        vec![
            "data:image/handwriting-inline;base64,0",
            "data:image/png;base64,AAAA",
            "data:image/png;base64,AAAA"
        ]
    );
    assert!(nodes.iter().any(|n| matches!(n, Node::Fraction(_, _))));
    assert!(
        nodes
            .iter()
            .filter(|n| matches!(n, Node::Char('!')))
            .count()
            >= 3
    );
}

#[test]
fn script_weight_changes_only_selected_rows_even_with_latin_flow() {
    let mut r = request("中文\n1234\nWavy");
    r.params.line_spacing = 52.;
    r.params.height = Some(220);
    r.params.background_ruled = false;
    for flow in [0, 60] {
        r.params.latin_flow = flow;
        let mass = |image: &RgbaImage, y| {
            image::imageops::crop_imm(image, 0, y, 240, 52)
                .to_image()
                .pixels()
                .map(|p| u64::from(255 - p[0]))
                .sum::<u64>()
        };
        let sample = |r: &RenderRequest| {
            let image = pages(r).remove(0);
            [16, 68, 120].map(|y| mass(&image, y))
        };
        r.params.han_thickness = 0.;
        r.params.latin_thickness = 0.;
        r.params.digit_thickness = 0.;
        let [han, digits, letters] = sample(&r);
        r.params.latin_thickness = -0.6;
        let thin = sample(&r);
        assert_eq!(thin[..2], [han, digits]);
        assert!(thin[2] > 0 && thin[2] < letters);
        r.params.digit_thickness = 0.6;
        let both = sample(&r);
        assert_eq!(both[0], han);
        assert_eq!(both[2], thin[2]);
        assert!(both[1] > digits);
        for offset in [-0.4, 0.4] {
            r.params.han_thickness = offset;
            let adjusted = sample(&r);
            assert_eq!(adjusted[1..], both[1..]);
            assert!(adjusted[0] > 0);
            if offset < 0. {
                assert!(adjusted[0] < han);
            } else {
                assert!(adjusted[0] > han);
            }
        }
    }
}

#[test]
fn han_weight_does_not_move_right_aligned_letters_or_digits() {
    let mut r = request(">>> A2   春");
    let original = pages(&r).remove(0);
    r.params.han_thickness = 2.;
    let thicker = pages(&r).remove(0);
    let prefix = |p: &RgbaImage| image::imageops::crop_imm(p, 0, 0, 195, 180).to_image();
    let before = prefix(&original);
    assert!(before.pixels().any(|p| p[0] < 128));
    assert!(before == prefix(&thicker));
    assert_ne!(original, thicker);
}

#[test]
fn han_weight_preserves_seeded_strokes_on_the_same_and_following_pages() {
    let mut r = request("春风落纸\n\nA2, Ω 7\n---\nPanache 2026");
    r.params.full_preview = true;
    r.params.line_spacing = 48.;
    r.params.font_size = 31.;
    r.params.width = Some(360);
    r.params.height = Some(200);
    r.params.han_variation = 45;
    r.params.latin_flow = 60;
    r.params.optical_spacing = 55;
    r.params.ink_depth_sigma = 30.;
    r.params.latin_thickness = -0.2;
    r.params.digit_thickness = 0.2;
    for (jitter, fine, grid) in [
        (0., false, false),
        (1., false, false),
        (1., true, false),
        (1., false, true),
    ] {
        r.params.perturb_x_sigma = jitter;
        r.params.perturb_y_sigma = jitter;
        r.params.perturb_theta_sigma = jitter * 0.025;
        r.params.fine_edit = fine;
        r.params.monospaced = grid;
        r.params.han_thickness = 0.;
        let original = pages(&r);
        assert_eq!(original.len(), 2);
        let split = 100 * 360 * 4;
        let (han, mixed) = original[0].as_raw().split_at(split);
        for offset in [-1.2, 0.6, 2.] {
            r.params.han_thickness = offset;
            let adjusted = pages(&r);
            let (changed, untouched) = adjusted[0].as_raw().split_at(split);
            assert_ne!(changed, han);
            assert!(
                untouched == mixed,
                "jitter={jitter}, fine={fine}, grid={grid}, offset={offset}"
            );
            assert!(adjusted[1..] == original[1..]);
        }
    }
}

#[test]
fn latin_fonts_and_scaling_leave_cjk_and_main_digits_unchanged() {
    let mut request = request("中\n1234\nWavy");
    let original = pages(&request).remove(0);
    for id in [
        "handlee",
        "patrick_hand",
        "indie_flower",
        "kalam",
        "shadows_into_light",
    ] {
        let settings =
            Parameters::from_form(&HashMap::from([("latin_font_option".into(), id.into())]))
                .unwrap();
        request.params.latin_font = settings.latin_font;
        request.params.latin_font_scale = 100;
        request.params.latin_digits = false;
        let changed = pages(&request).remove(0);
        let crop = |im: &RgbaImage, y| image::imageops::crop_imm(im, 0, y, 240, 36).to_image();
        assert_eq!(crop(&original, 10), crop(&changed, 10), "{id}");
        assert_eq!(crop(&original, 46), crop(&changed, 46), "{id}");
        assert_ne!(crop(&original, 82), crop(&changed, 82), "{id}");
        request.params.latin_digits = true;
        request.params.latin_font_scale = 115;
        let scaled = pages(&request).remove(0);
        assert_eq!(crop(&original, 10), crop(&scaled, 10), "{id}");
        assert_ne!(crop(&original, 46), crop(&scaled, 46), "{id}");
        assert_ne!(crop(&changed, 82), crop(&scaled, 82), "{id}");
        let baseline = |im: &RgbaImage| {
            crop(im, 82)
                .enumerate_pixels()
                .filter(|(_, _, pixel)| pixel[0] < 200)
                .map(|(_, row, _)| row)
                .max()
                .unwrap()
        };
        assert!(baseline(&scaled).abs_diff(baseline(&changed)) <= 3, "{id}");
    }
}

#[test]
fn opt_in_paragraph_indent_uses_two_cells_and_keeps_explicit_indent() {
    let original = request("中\n　　中");
    let reference = pages(&original).remove(0);
    let mut indented = original;
    indented.params.first_line_indent = true;
    indented.params.monospaced = true;
    let actual = pages(&indented).remove(0);
    let left = |image: &RgbaImage, start, end| {
        image
            .enumerate_pixels()
            .filter(|(_, y, pixel)| *y >= start && *y < end && pixel[0] < 200)
            .map(|(x, _, _)| x)
            .min()
            .unwrap()
    };
    assert!(left(&actual, 10, 46) >= left(&reference, 10, 46) + 46);
    assert_eq!(left(&actual, 10, 46), left(&actual, 46, 82));
}

#[test]
fn layered_preview_zip_and_pdf_keep_the_same_paper_and_ink() {
    for pattern in [None, Some(PaperPattern::Grid), Some(PaperPattern::Dots)] {
        assert_layered_export_parity(pattern);
    }
}

fn assert_layered_export_parity(pattern: Option<PaperPattern>) {
    use base64::{Engine, engine::general_purpose::STANDARD};
    use handwriting_core::generation::{self, Output};
    use std::io::Read;

    let mut request = request("墨迹测试 x² (a)/(b)");
    let mut paper = RgbaImage::from_pixel(240, 180, Rgba([233, 221, 201, 255]));
    for x in 0..240 {
        paper.put_pixel(x, 92, Rgba([73, 62, 54, 255]));
    }
    if pattern.is_none() {
        request.background = Some(export::png(&paper).unwrap());
        request.params.width = None;
        request.params.height = None;
    } else {
        request.params.paper_pattern = pattern;
        request.params.latin_font = Some(fonts::LatinFont::Kalam);
        request.params.latin_font_scale = 110;
        request.params.latin_digits = true;
    }
    request.params.ink_layers = true;
    request.params.fill = [12, 34, 56, 255];
    request.params.ink_opacity = 48;
    request.params.ink_thickness = 1.4;
    request.params.ink_softness = 0.3;
    request.params.ink_depth_sigma = 8.;
    request.params.perturb_x_sigma = 1.;
    let cancel = Cancellation::default();
    let mut preview = Vec::new();
    generation::generate(
        &request,
        &cancel,
        Output::InkLayers(&mut |_, page| {
            preview.push(page);
            Ok(())
        }),
        |_| Ok(()),
    )
    .unwrap();
    assert_eq!(preview.len(), 1);
    let decode = |source: &str| {
        image::load_from_memory(&STANDARD.decode(source).unwrap())
            .unwrap()
            .into_rgba8()
    };
    let decoded = decode(&preview[0].paper);
    if let Some(style) = pattern {
        let blank = Rgba([255, 255, 255, 255]);
        assert_eq!(decoded[(5, 46)], blank);
        assert_eq!(decoded[(46, 5)], blank);
        assert_ne!(decoded[(46, 46)], blank);
        assert_ne!(decoded[(46, 82)], blank);
        assert_eq!(decoded[(30, 46)] != blank, style == PaperPattern::Grid);
        assert_eq!(decoded[(46, 56)] != blank, style == PaperPattern::Grid);
    } else {
        assert_eq!(decoded, paper);
    }
    let mask = decode(preview[0].ink.as_deref().unwrap());
    assert!(mask.pixels().any(|p| p[3] > 0));
    assert_eq!(mask[(5, 92)][3], 0);
    let expected = pages(&request).remove(0);
    assert_ne!(expected, decoded);
    assert_eq!(expected[(5, 92)], decoded[(5, 92)]);

    let mut archive = Cursor::new(Vec::new());
    generation::generate(&request, &cancel, Output::Zip(&mut archive), |_| Ok(())).unwrap();
    let mut zip = zip::ZipArchive::new(archive).unwrap();
    let mut png = Vec::new();
    zip.by_name("0.png").unwrap().read_to_end(&mut png).unwrap();
    assert_eq!(
        image::load_from_memory(&png).unwrap().into_rgba8(),
        expected
    );

    let mut pdf = Vec::new();
    generation::generate(&request, &cancel, Output::Pdf(&mut pdf), |_| Ok(())).unwrap();
    let stream = b"stream\n";
    let start = pdf
        .windows(stream.len())
        .position(|bytes| bytes == stream)
        .unwrap();
    let mut rgb = Vec::new();
    flate2::read::ZlibDecoder::new(&pdf[start + stream.len()..])
        .read_to_end(&mut rgb)
        .unwrap();
    assert_eq!(
        &rgb,
        DynamicImage::ImageRgba8(expected).into_rgb8().as_raw()
    );
}
