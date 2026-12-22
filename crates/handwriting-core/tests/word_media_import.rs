//! Embedded diagrams remain images through DOCX extraction and handwriting rendering.
use base64::{Engine, engine::general_purpose::STANDARD};
use handwriting_core::{
    Cancellation, FontBook, Limits, Parameters, RenderRequest, document, export, imaging, render,
    text::{self, Node},
};
use image::{DynamicImage, ImageFormat, Rgba, RgbaImage};
use std::io::{Cursor, Write};

const W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";

fn diagram(format: ImageFormat) -> Vec<u8> {
    let image = RgbaImage::from_fn(48, 32, |x, y| {
        if (8..=40).contains(&x) && (y == 8 || y == 24)
            || (8..=24).contains(&y) && (x == 8 || x == 40)
            || (22..=26).contains(&x) && (12..=20).contains(&y)
        {
            Rgba([0, 0, 0, 255])
        } else {
            Rgba([255, 255, 255, 255])
        }
    });
    let mut bytes = Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(image)
        .into_rgb8()
        .write_to(&mut bytes, format)
        .unwrap();
    bytes.into_inner()
}

fn drawing(id: &str) -> String {
    format!(r#"<w:r><w:drawing><a:blip r:embed="{id}"/></w:drawing></w:r>"#)
}

fn relationship(id: &str, target: &str, external: bool) -> String {
    let mode = if external { "External" } else { "Internal" };
    format!(r#"<Relationship Id="{id}" Type="{R}/image" Target="{target}" TargetMode="{mode}"/>"#)
}

fn relationships(body: &str) -> String {
    format!(
        r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{body}</Relationships>"#
    )
}

fn package(body: &str, rels: &str, extras: &[(&str, &[u8])]) -> Vec<u8> {
    let xml = format!(
        r#"<w:document xmlns:w="{W}" xmlns:r="{R}" xmlns:a="{A}" xmlns:v="urn:schemas-microsoft-com:vml"><w:body>{body}</w:body></w:document>"#
    );
    let rels = relationships(rels);
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (path, data) in [
        ("word/document.xml", xml.as_bytes()),
        ("word/_rels/document.xml.rels", rels.as_bytes()),
    ]
    .into_iter()
    .chain(extras.iter().copied())
    {
        zip.start_file(path, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(data).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

fn images(source: &str) -> Vec<String> {
    text::parse(source)
        .into_iter()
        .filter_map(|node| match node {
            Node::Image { data, .. } => Some(data),
            _ => None,
        })
        .collect()
}

#[test]
fn png_jpeg_and_repeated_references_keep_text_order_and_decodable_pixels() {
    let png = diagram(ImageFormat::Png);
    let jpeg = diagram(ImageFormat::Jpeg);
    let body = format!(
        "<w:p><w:r><w:t>before</w:t></w:r>{}<w:r><w:t>between</w:t></w:r>{}{}<w:r><w:t>after</w:t></w:r></w:p>",
        drawing("png"),
        drawing("jpeg"),
        drawing("png")
    );
    let bytes = package(
        &body,
        &format!(
            "{}{}",
            relationship("png", "media/diagram.png", false),
            relationship("jpeg", "media/diagram.jpg", false)
        ),
        &[
            ("word/media/diagram.png", &png),
            ("word/media/diagram.jpg", &jpeg),
        ],
    );
    let limits = Limits {
        max_text_chars: 160,
        ..Limits::default()
    };
    let output = document::extract("science.docx", &bytes, &limits).unwrap();
    let data = images(&output);
    assert_eq!(data.len(), 3);
    assert_eq!(data[0], data[2]);
    let first = output.find(&data[0]).unwrap();
    let second = output.find(&data[1]).unwrap();
    assert!(output.find("before").unwrap() < first);
    assert!(first < output.find("between").unwrap());
    assert!(output.find("between").unwrap() < second);
    assert!(second < output.rfind("after").unwrap());
    for data in data {
        let raw = STANDARD.decode(data.split_once(',').unwrap().1).unwrap();
        let image = imaging::decode(&raw, &limits).unwrap();
        assert_eq!((image.width(), image.height()), (48, 32));
    }
    handwriting_core::validate_document(&output, &limits).unwrap();
    assert!(output.chars().count() > limits.max_text_chars);
}

#[test]
fn vml_and_note_relationships_are_scoped_to_their_source_parts() {
    let png = diagram(ImageFormat::Png);
    let jpeg = diagram(ImageFormat::Jpeg);
    let notes = format!(
        r#"<w:footnotes xmlns:w="{W}" xmlns:r="{R}" xmlns:a="{A}"><w:footnote w:id="1"><w:p>{}</w:p></w:footnote></w:footnotes>"#,
        drawing("same")
    );
    let note_rels = relationships(&relationship("same", "media/note.jpg", false));
    let bytes = package(
        r#"<w:p><w:r><w:pict><v:imagedata r:id="same"/></w:pict><w:footnoteReference w:id="1"/></w:r></w:p>"#,
        &relationship("same", "media/main.png", false),
        &[
            ("word/media/main.png", &png),
            ("word/media/note.jpg", &jpeg),
            ("word/footnotes.xml", notes.as_bytes()),
            ("word/_rels/footnotes.xml.rels", note_rels.as_bytes()),
        ],
    );
    let output = document::extract("notes.docx", &bytes, &Limits::default()).unwrap();
    let data = images(&output);
    assert_eq!(data.len(), 2);
    assert!(data[0].starts_with("data:image/png;"));
    assert!(data[1].starts_with("data:image/jpeg;"));
}

#[test]
fn package_uri_targets_support_escaped_names_and_strict_namespaces() {
    let png = diagram(ImageFormat::Png);
    let body = r#"<w:p><w:r><w:drawing><d:blip xmlns:d="http://purl.oclc.org/ooxml/drawingml/main" xmlns:s="http://purl.oclc.org/ooxml/officeDocument/relationships" s:embed="image"/></w:drawing></w:r></w:p>"#;
    let rels = relationship("image", "/word/media/a%20b.png", false)
        .replace(R, "http://purl.oclc.org/ooxml/officeDocument/relationships");
    let bytes = package(body, &rels, &[("word/media/a b.png", &png)]);
    let source = document::extract("strict.docx", &bytes, &Limits::default()).unwrap();
    assert_eq!(images(&source).len(), 1);
}

#[test]
fn external_unsafe_and_unsupported_media_do_not_become_active_images() {
    let rels = [
        relationship("external", "https://example.invalid/image.png", true),
        relationship("escape", "../../outside.png", false),
        relationship("vector", "media/vector.svg", false),
    ]
    .join("");
    let body = format!(
        "<w:p>{}{}{}<w:r><w:t>safe</w:t></w:r></w:p>",
        drawing("external"),
        drawing("escape"),
        drawing("vector")
    );
    let bytes = package(&body, &rels, &[("word/media/vector.svg", b"<svg/>")]);
    let result =
        document::extract_with_warnings("unsafe.docx", &bytes, &Limits::default()).unwrap();
    assert!(images(&result.text).is_empty());
    assert_eq!(result.text, "safe");
    assert_eq!(result.warnings, ["unsupported_word_image"]);
}

#[test]
fn unsupported_drawing_and_ole_objects_warn_without_emitting_placeholder_text() {
    let bytes = package(
        r#"<w:p><w:r><w:t>body</w:t><w:drawing><d:relIds xmlns:d="http://schemas.openxmlformats.org/drawingml/2006/diagram"/></w:drawing><w:object><o:OLEObject xmlns:o="urn:schemas-microsoft-com:office:office" r:id="object"/></w:object></w:r></w:p>"#,
        "",
        &[],
    );
    let result =
        document::extract_with_warnings("unsupported.docx", &bytes, &Limits::default()).unwrap();
    assert_eq!(result.text, "body");
    assert_eq!(result.warnings, ["unsupported_word_image"]);
}

#[test]
fn image_blocks_survive_adjacent_urls_paths_and_other_images() {
    let png = diagram(ImageFormat::Png);
    for prefix in [
        "https://example.invalid/plot/",
        r"C:\experiment\plot.png",
        "relative/plot.png",
    ] {
        let body = format!(
            "<w:p><w:r><w:t>{prefix}</w:t></w:r>{}{}<w:r><w:t>after</w:t></w:r></w:p>",
            drawing("image"),
            drawing("image")
        );
        let bytes = package(
            &body,
            &relationship("image", "media/a.png", false),
            &[("word/media/a.png", &png)],
        );
        let result =
            document::extract_with_warnings("adjacent.docx", &bytes, &Limits::default()).unwrap();
        assert_eq!(images(&result.text).len(), 2, "{prefix}");
        assert!(result.warnings.is_empty());
        assert!(result.text.starts_with(prefix));
        assert!(result.text.ends_with("after"));
    }
}

#[test]
fn literal_fences_warn_and_remove_unrenderable_image_payloads() {
    let png = diagram(ImageFormat::Png);
    for (open, close) in [
        ("```", "```"),
        ("~~~", "~~~"),
        ("\u{2063}\u{2060}", "\u{2063}\u{2064}"),
    ] {
        let body = format!(
            "<w:p><w:r><w:t>{open}</w:t></w:r>{}<w:r><w:t>{close}</w:t></w:r></w:p>",
            drawing("image")
        );
        let bytes = package(
            &body,
            &relationship("image", "media/a.png", false),
            &[("word/media/a.png", &png)],
        );
        let limits = Limits {
            max_text_chars: 30,
            ..Limits::default()
        };
        let result = document::extract_with_warnings("literal.docx", &bytes, &limits).unwrap();
        assert!(images(&result.text).is_empty());
        assert!(!result.text.contains("data:image/"));
        assert_eq!(result.warnings, ["unsupported_word_image"]);
        assert!(result.text.contains(open));
        assert!(result.text.contains(close));
    }
}

#[test]
fn deleted_hidden_and_field_instruction_images_are_not_read_or_warned() {
    let image = r#"<w:drawing><a:blip r:embed="missing"/></w:drawing>"#;
    let body = format!(
        r#"<w:p><w:del><w:r>{image}</w:r></w:del><w:moveFrom><w:r>{image}</w:r></w:moveFrom><w:r><w:rPr><w:vanish/></w:rPr>{image}</w:r><w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r>{image}</w:r><w:r><w:fldChar w:fldCharType="separate"/><w:t>visible result</w:t><w:fldChar w:fldCharType="end"/></w:r></w:p>"#
    );
    let result = document::extract_with_warnings(
        "visibility.docx",
        &package(&body, "", &[]),
        &Limits::default(),
    )
    .unwrap();
    assert_eq!(result.text, "visible result");
    assert!(result.warnings.is_empty());
}

#[test]
fn alternate_content_reads_only_the_selected_image_branch() {
    let png = diagram(ImageFormat::Png);
    let body = format!(
        r#"<w:p><mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006"><mc:Choice Requires="a">{}</mc:Choice><mc:Fallback>{}</mc:Fallback></mc:AlternateContent></w:p>"#,
        drawing("image"),
        drawing("missing")
    );
    let bytes = package(
        &body,
        &relationship("image", "media/a.png", false),
        &[("word/media/a.png", &png)],
    );
    let result =
        document::extract_with_warnings("choice.docx", &bytes, &Limits::default()).unwrap();
    assert_eq!(images(&result.text).len(), 1);
    assert!(result.warnings.is_empty());
}

#[test]
fn referenced_images_obey_pixel_and_aggregate_decoded_budgets() {
    let png = diagram(ImageFormat::Png);
    let bytes = package(
        &format!("<w:p>{}</w:p>", drawing("image")),
        &relationship("image", "media/a.png", false),
        &[("word/media/a.png", &png)],
    );
    let limits = Limits {
        max_pixels: 100,
        ..Limits::default()
    };
    assert_eq!(
        document::extract("large.docx", &bytes, &limits)
            .unwrap_err()
            .code,
        "image_limit"
    );
    let limits = Limits {
        max_archive_bytes: 5_000,
        ..Limits::default()
    };
    assert_eq!(
        document::extract("large.docx", &bytes, &limits)
            .unwrap_err()
            .code,
        "image_limit"
    );
    let repeated = package(
        &format!("<w:p>{}{}</w:p>", drawing("image"), drawing("image")),
        &relationship("image", "media/a.png", false),
        &[("word/media/a.png", &png)],
    );
    let limits = Limits {
        max_archive_bytes: 10_000,
        ..Limits::default()
    };
    assert_eq!(
        document::extract("repeated.docx", &repeated, &limits)
            .unwrap_err()
            .code,
        "image_limit"
    );
}

#[test]
fn image_payload_exemption_does_not_exempt_body_or_duplicated_table_images() {
    let png = diagram(ImageFormat::Png);
    let rels = relationship("image", "media/a.png", false);
    let body = format!(
        "<w:p><w:r><w:t>{}</w:t></w:r>{}</w:p>",
        "x".repeat(101),
        drawing("image")
    );
    let bytes = package(&body, &rels, &[("word/media/a.png", &png)]);
    let limits = Limits {
        max_text_chars: 100,
        ..Limits::default()
    };
    assert_eq!(
        document::extract("body.docx", &bytes, &limits)
            .unwrap_err()
            .code,
        "text_limit"
    );
    let body = format!(
        r#"<w:tbl><w:tr><w:tc><w:tcPr><w:gridSpan w:val="2"/></w:tcPr><w:p>{}</w:p></w:tc></w:tr></w:tbl>"#,
        drawing("image")
    );
    let bytes = package(&body, &rels, &[("word/media/a.png", &png)]);
    let limits = Limits {
        max_archive_bytes: 10_000,
        ..Limits::default()
    };
    assert_eq!(
        document::extract("table.docx", &bytes, &limits)
            .unwrap_err()
            .code,
        "image_limit"
    );
}

#[test]
fn imported_diagram_renders_as_visible_handdrawn_ink() {
    let png = diagram(ImageFormat::Png);
    let bytes = package(
        &format!("<w:p>{}</w:p>", drawing("image")),
        &relationship("image", "media/a.png", false),
        &[("word/media/a.png", &png)],
    );
    let source = document::extract("diagram.docx", &bytes, &Limits::default()).unwrap();
    assert_eq!(images(&source).len(), 1);
    let font_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/font_assets/霞鹜文楷.ttf");
    let font = FontBook::load(&std::fs::read(font_path).unwrap()).unwrap();
    let request = RenderRequest {
        text: source,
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
            ..Parameters::default()
        },
    };
    let mut pages = vec![];
    render(&request, &Cancellation::default(), |_, image| {
        pages.push(image);
        Ok(())
    })
    .unwrap();
    assert_eq!(pages.len(), 1);
    assert!(
        pages[0]
            .pixels()
            .filter(|p| p[0] < 180 && p[1] < 180 && p[2] < 180)
            .count()
            > 30
    );
    let exported = export::png(&pages[0]).unwrap();
    assert_eq!(image::load_from_memory(&exported).unwrap().width(), 240);
}
