//! 2026-10-31：固定请求对照原始 render/export 组合，验证共享编排不改变输出。
use handwriting_core::{
    generation::{self, Event, Output},
    *,
};
use std::{
    io::{Cursor, Read},
    path::PathBuf,
};
#[path = "support/images.rs"]
mod image_support;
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
            seed: 42,
            ..Parameters::default()
        },
    }
}

#[test]
fn projected_ink_only_keeps_photo_coordinates_and_pdf_paper() {
    use image::{Rgba, RgbaImage};
    let mut req = request("坐标");
    req.params.fine_edit = true;
    req.params.transparent_background = true;
    let paper = RgbaImage::from_pixel(300, 220, Rgba([170, 180, 190, 255]));
    let map = photo::PaperProjection::Rotated {
        angle: 0.,
        layout_center: [0., 0.],
        photo_center: [40., 25.],
    };
    let render = |req: &RenderRequest| {
        let mut result = None;
        handwriting_core::render::render_on_photo(
            req,
            &Cancellation::default(),
            1,
            &map,
            &paper,
            |_, img| {
                result = Some(img);
                Ok(())
            },
        )
        .unwrap();
        result.unwrap()
    };
    let ink = render(&req);
    assert_eq!(ink.dimensions(), paper.dimensions());
    assert_eq!(ink[(0, 0)][3], 0);
    let (x, y, _) = ink
        .enumerate_pixels()
        .find(|(_, _, p)| p[3] == 255)
        .unwrap();
    assert!(x >= 40 && y >= 25);
    req.params.pdf_save = true;
    let on_paper = render(&req);
    assert_eq!(on_paper[(0, 0)], paper[(0, 0)]);
    assert_eq!(on_paper[(x, y)], ink[(x, y)]);
}

#[test]
fn guided_homework_keeps_visible_strokes_inside_the_measured_rows() {
    use image::RgbaImage;
    let mut req = request("进程状态\ngypq\n(1) 就绪\n(2) 运行\n转换说明\n进程状态");
    req.fonts = FontBook::new(
        &std::fs::read(root().join("assets/font_assets/李国夫手写体.ttf")).unwrap(),
        &[],
    )
    .unwrap();
    req.params = Parameters {
        width: Some(320),
        height: Some(330),
        layout_style: LayoutStyle::Homework,
        guided_rows: true,
        background_ruled: true,
        fine_edit: true,
        transparent_background: true,
        left_margin: 42.,
        right_margin: 40.,
        top_margin: 18.,
        bottom_margin: 24.,
        perturb_x_sigma: 1.,
        perturb_y_sigma: 1.,
        perturb_theta_sigma: 0.07,
        font_size_sigma: 1.5,
        ..req.params
    };
    let cols = std::array::from_fn(|i| i as f32 * 40.);
    let map = photo::PaperProjection::Rulings {
        first: 54.,
        step: 36.,
        layout_edges: [42., 280.],
        columns: cols,
        rows: (0..8)
            .map(|row| {
                let r = row as f32;
                photo::Ruling {
                    edges: [52. - r * 4., 260. + r * 5.],
                    heights: cols.map(|x| 62. + 25. * r + 1.3 * r * r - 0.04 * x),
                    curve: Vec::new(),
                }
            })
            .collect(),
    };
    let photo = RgbaImage::new(320, 330);
    for seed in [1, 12, 27, 42, 101] {
        req.params.seed = seed;
        let mut lefts = [f32::INFINITY; 6];
        handwriting_core::render::render_on_photo(
            &req,
            &Cancellation::default(),
            1,
            &map,
            &photo,
            |_, ink| {
                for (x, y, _) in ink.enumerate_pixels().filter(|(_, _, p)| p[3] >= 32) {
                    let [px, py] = map.paper_point([x as f32, y as f32]);
                    let row = ((py - 18.) / 36.).floor() as i32;
                    assert!((0..6).contains(&row), "seed {seed}, row {row}");
                    let clearance = 54. + row as f32 * 36. - py;
                    assert!(
                        (2.0..34.).contains(&clearance),
                        "seed {seed}, row {row}, gap {clearance}"
                    );
                    lefts[row as usize] = lefts[row as usize].min(px - 42.);
                }
                Ok(())
            },
        )
        .unwrap();
        for (row, start) in lefts.into_iter().enumerate() {
            let expected = if [2, 3].contains(&row) { 24. } else { 0. };
            assert!(
                (start - expected).abs() < 9.,
                "seed {seed}, row {row}, start {start}"
            );
        }
    }
    req.text = "(1) ".to_owned() + &"进程状态".repeat(5);
    let (_, glyphs) = fine_edit::inspect_page(&req, 1, &Cancellation::default()).unwrap();
    let wrapped = glyphs
        .iter()
        .find(|glyph| glyph.baseline > glyphs[0].baseline)
        .unwrap();
    assert!((wrapped.bounds[0] + fine_edit::PAD as i32 - 42).abs() < 9);
}

#[test]
fn guided_diagram_reserves_whole_rows_before_the_following_text() {
    let mut req = request(
        "题目\n\\begin{circuitikz}\n\\draw (0,0) to[V,l=$U_s$] (0,3) to[R,l=$R_1$] (4,3) to[C,l=$C_1$] (4,0) -- (0,0);\n\\end{circuitikz}\n转换说明",
    );
    req.params.height = Some(460);
    req.params.fine_edit = true;
    req.params.guided_rows = true;
    req.params.background_ruled = true;
    req.params.layout_style = LayoutStyle::Homework;
    let (_, glyphs) = fine_edit::inspect_page(&req, 1, &Cancellation::default()).unwrap();
    let diagram = glyphs.iter().find(|g| g.is_native_diagram).unwrap();
    let padding = fine_edit::PAD as i32;
    let ink_top = |g: &fine_edit::GlyphBounds| g.bounds[1] + padding;
    let ink_bottom = |g: &fine_edit::GlyphBounds| g.bounds[1] + g.bounds[3] - padding;
    let after = glyphs.iter().find(|g| g.id > diagram.id).unwrap();
    let step = req.params.line_spacing as i32;
    assert!(ink_bottom(diagram) - ink_top(diagram) > step);
    assert!(ink_top(diagram) > glyphs[0].baseline);
    assert!(ink_bottom(diagram) < diagram.baseline);
    assert_eq!(after.baseline, diagram.baseline + step);
    assert!(ink_top(after) > diagram.baseline);
}

#[test]
fn guided_large_type_can_use_multiple_rows_and_pages() {
    let mut req = request("进程状态\n银行家算法\n转换说明\n进程状态");
    req.params.fine_edit = true;
    req.params.full_preview = true;
    req.params.preview = false;
    req.params.guided_rows = true;
    req.params.background_ruled = true;
    req.params.font_size = req.params.line_spacing;
    req.params.font_size_sigma = 100.;
    req.params.perturb_y_sigma = 1.;
    let cancel = Cancellation::default();
    for seed in [1, 12, 27, 42] {
        req.params.seed = seed;
        let count = handwriting_core::render::count_pages(&req, &cancel).unwrap();
        let mut ids = Vec::new();
        for page in 1..=count {
            let (_, glyphs) = fine_edit::inspect_page(&req, page, &cancel).unwrap();
            for g in glyphs {
                let pad = fine_edit::PAD as i32;
                let top = g.bounds[1] + pad;
                let bottom = g.bounds[1] + g.bounds[3] - pad;
                assert!(
                    top >= 10 && bottom <= 170,
                    "seed {seed}, page {page}, [{top}, {bottom})"
                );
                ids.push(g.id);
            }
        }
        assert!(ids.windows(2).all(|p| p[0] < p[1]));
        assert!(count > 1);
    }
}

#[test]
fn standard_wrap_keeps_words_and_closing_punctuation_with_their_neighbours() {
    fn lines(text: &str, width: u32) -> Vec<String> {
        let mut req = request(text);
        req.params.width = Some(width);
        req.params.monospaced = true;
        req.params.fine_edit = true;
        req.params.full_preview = true;
        let source: Vec<_> = text.encode_utf16().collect();
        let (_, glyphs) = fine_edit::inspect_page(&req, 1, &Cancellation::default()).unwrap();
        let mut lines = Vec::<String>::new();
        let mut previous = None;
        for glyph in glyphs {
            if previous != Some(glyph.baseline) {
                lines.push(String::new());
                previous = Some(glyph.baseline);
            }
            let [start, end] = glyph.source_utf16.unwrap();
            let letters = String::from_utf16(&source[start as usize..end as usize]).unwrap();
            lines.last_mut().unwrap().push_str(&letters);
        }
        lines
    }
    assert_eq!(lines("12345 planet,", 140), ["12345", "planet,"]);
    assert_eq!(lines("中文混排好，", 140), ["中文混排", "好，"]);
    assert_eq!(lines("中文 planet!", 140), ["中文", "planet!"]);
    assert_eq!(lines("12345 nice ,", 140), ["12345", "nice,"]);
    assert_eq!(lines("a              ,", 140), ["a,"]);
    assert_eq!(lines("12345 café", 130), ["12345", "café"]);
    assert_eq!(lines("12345 résumé", 140), ["12345", "résumé"]);
    assert_eq!(lines("prefix don't", 140), ["prefix", "don't"]);
    assert_eq!(lines("1234567890123456", 140), ["1234567890", "123456"]);
    assert_eq!(lines("end\n，start", 140), ["end", "，start"]);
}

#[test]
fn first_word_reclaims_indent_only_if_needed_and_wrapped_words_start_at_the_margin() {
    let layout = |text: &str, indent| {
        let mut req = request(text);
        req.params.width = Some(140);
        req.params.monospaced = true;
        req.params.first_line_indent = indent;
        req.params.fine_edit = true;
        fine_edit::inspect_page(&req, 1, &Cancellation::default())
            .unwrap()
            .1
    };
    let reference = layout("notebook", false);
    let indented = layout("notebook", true);
    assert_eq!(reference.len(), 8);
    assert_eq!(indented.len(), reference.len());
    for (a, b) in indented.iter().zip(reference) {
        assert_eq!((a.baseline, a.bounds), (b.baseline, b.bounds));
    }
    assert!(layout("note", true)[0].bounds[0] > layout("note", false)[0].bounds[0]);
    let wrapped = layout("12345 planet,", false);
    let alone = layout("planet,", false);
    assert!(wrapped[5].baseline > wrapped[0].baseline);
    assert_eq!(wrapped[5].bounds[0], alone[0].bounds[0]);
}

#[test]
fn transparent_png_and_zip_keep_ink_alpha_and_pdf_keeps_the_paper() {
    use base64::{Engine, engine::general_purpose::STANDARD};
    let cancel = Cancellation::default();
    for (uploaded, layered, fine) in [
        (false, false, false),
        (false, true, false),
        (true, true, false),
        (true, true, true),
    ] {
        let mut req = request("Ink\n---\nTwo");
        req.params.preview = false;
        req.params.underlined = true;
        req.params.ink_layers = layered;
        req.params.fine_edit = fine;
        req.params.fill = [35, 90, 160, 160];
        if uploaded {
            req.params.width = None;
            req.params.height = None;
            req.background = Some(
                export::png(&image::RgbaImage::from_pixel(
                    240,
                    180,
                    image::Rgba([32, 40, 55, 255]),
                ))
                .unwrap(),
            );
        }
        let pdf = |req: &RenderRequest| {
            let mut bytes = Vec::new();
            generation::generate(req, &cancel, Output::Pdf(&mut bytes), |_| Ok(())).unwrap();
            bytes
        };
        let opaque_pdf = pdf(&req);
        req.params.transparent_background = true;
        assert_eq!(pdf(&req), opaque_pdf);
        // Locate solid ink independently of the alpha under test, once per page.
        let alpha = req.params.fill[3];
        req.params.fill[3] = 255;
        let mut solid_points = Vec::new();
        render(&req, &cancel, |_, page| {
            let (x, y, _) = page
                .enumerate_pixels()
                .find(|(_, _, p)| p[3] == 255)
                .unwrap();
            solid_points.push((x, y));
            Ok(())
        })
        .unwrap();
        req.params.fill[3] = alpha;
        let mut pngs = Vec::new();
        generation::generate(
            &req,
            &cancel,
            Output::Preview(&mut |index, bytes| {
                let im = image::load_from_memory(&bytes).unwrap().to_rgba8();
                assert_eq!(im.dimensions(), (240, 180));
                assert_eq!(im[(0, 0)][3], 0);
                assert_eq!(im[(150, 46)][3], 0);
                let solid = im[solid_points[index]];
                assert_eq!(solid[3], alpha, "fully covered stroke");
                assert!(solid[2] > solid[0]);
                pngs.push(bytes);
                Ok(())
            }),
            |_| Ok(()),
        )
        .unwrap();
        assert_eq!(pngs.len(), 2);
        if layered {
            generation::generate(
                &req,
                &cancel,
                Output::InkLayers(&mut |_, page| {
                    let paper = image::load_from_memory(&STANDARD.decode(page.paper).unwrap())
                        .unwrap()
                        .to_rgba8();
                    assert!(paper.pixels().all(|p| p[3] == 0));
                    Ok(())
                }),
                |_| Ok(()),
            )
            .unwrap();
        }
        let mut bytes = Cursor::new(vec![]);
        generation::generate(&req, &cancel, Output::Zip(&mut bytes), |_| Ok(())).unwrap();
        let mut zip = zip::ZipArchive::new(bytes).unwrap();
        assert_eq!(zip.len(), pngs.len());
        for (index, png) in pngs.iter().enumerate() {
            let mut entry = Vec::new();
            zip.by_index(index)
                .unwrap()
                .read_to_end(&mut entry)
                .unwrap();
            assert_eq!(&entry, png);
        }
    }
}

#[test]
fn preview_prefix_stops_before_the_next_page_and_matches_export() {
    let mut request = request("第一页\n---\n第二页\n---\n第三页");
    request.params.preview = false;
    let cancel = Cancellation::default();
    let mut full = Vec::new();
    assert_eq!(
        render(&request, &cancel, |_, page| {
            full.push(page);
            Ok(())
        })
        .unwrap(),
        3
    );
    request.limits.max_pages = 2;
    let mut prefix = Vec::new();
    let count = render::render_until_page(&request, &cancel, 2, |_, page| {
        prefix.push(page);
        Ok(())
    })
    .unwrap();
    assert_eq!(count, 2);
    assert_eq!(prefix, full[..2]);
}

#[test]
fn current_page_preview_stops_at_the_target_and_omits_missing_pages() {
    let mut req = request("第一段\n---\n第二段\n---\n第三段");
    let cancel = Cancellation::default();
    let preview = |req: &RenderRequest| {
        let mut images = Vec::new();
        generation::generate(
            req,
            &cancel,
            Output::Preview(&mut |index, png| {
                assert_eq!(index, images.len());
                images.push(png);
                Ok(())
            }),
            |_| Ok(()),
        )
        .unwrap();
        images
    };
    let full = preview(&req);
    assert_eq!(full.len(), 3);
    req.params.preview_page = Some(2);
    req.limits.max_pages = 2;
    assert_eq!(preview(&req), full[1..2]);
    req.text = "只剩一页".into();
    assert!(preview(&req).is_empty());
}

#[test]
fn shared_pipeline_preserves_pages_pdf_and_zip() {
    for scenario in 0..5 {
        let mut request = request("手写 Hello √((a)/(b)) + x²\n---\n第二页");
        request.params.full_preview = true;
        request.params.perturb_x_sigma = 2.;
        request.params.perturb_theta_sigma = 0.03;
        if scenario == 1 {
            request.params.layout_style = LayoutStyle::Homework;
        }
        if scenario == 2 {
            request.background = Some(
                export::png(&image::RgbaImage::from_pixel(
                    240,
                    180,
                    image::Rgba([240, 235, 220, 255]),
                ))
                .unwrap(),
            );
        }
        if scenario == 3 {
            request.text = image_support::image_document();
        }
        if scenario == 4 {
            request.text = "分布表\n⟦ X | 0  1  2 ; ── ; P | ½  ¼  ¼ ⟧".into();
        }
        let cancel = Cancellation::default();
        let mut images = vec![];
        render(&request, &cancel, |_, image| {
            images.push(image);
            Ok(())
        })
        .unwrap();
        let expected: Vec<_> = images
            .iter()
            .map(|image| export::png(image).unwrap())
            .collect();
        let mut actual = vec![];
        let mut events = vec![];
        generation::generate(
            &request,
            &cancel,
            Output::Preview(&mut |index, bytes| {
                assert_eq!(index, actual.len());
                actual.push(bytes);
                Ok(())
            }),
            |event| {
                events.push(event);
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(actual, expected);
        assert_eq!(events[0], Event::Rendering);
        assert_eq!(events.last(), Some(&Event::PageReady(expected.len())));
        let mut original_pdf = export::PdfExport::new();
        for image in &images {
            original_pdf.add(image).unwrap();
        }
        let mut actual_pdf = vec![];
        generation::generate(&request, &cancel, Output::Pdf(&mut actual_pdf), |_| Ok(())).unwrap();
        assert_eq!(actual_pdf, original_pdf.finish());
        let mut actual_zip = Cursor::new(vec![]);
        generation::generate(&request, &cancel, Output::Zip(&mut actual_zip), |_| Ok(())).unwrap();
        let mut archive = zip::ZipArchive::new(actual_zip).unwrap();
        assert_eq!(archive.len(), expected.len());
        for (index, png) in expected.iter().enumerate() {
            let mut bytes = vec![];
            archive
                .by_name(&format!("{index}.png"))
                .unwrap()
                .read_to_end(&mut bytes)
                .unwrap();
            assert_eq!(&bytes, png);
        }
    }
}

#[test]
fn cancellation_at_export_boundary_never_finishes_pdf() {
    let request = request("取消");
    let cancel = Cancellation::default();
    let mut pdf = vec![];
    let error = generation::generate(&request, &cancel, Output::Pdf(&mut pdf), |event| {
        if event == Event::Exporting {
            cancel.cancel();
        }
        Ok(())
    })
    .unwrap_err();
    assert_eq!(error.code, "cancelled");
    assert!(pdf.is_empty());
}

#[test]
fn failed_page_sink_stops_before_publishing_progress() {
    let request = request("失败");
    let mut events = vec![];
    let error = generation::generate(
        &request,
        &Cancellation::default(),
        Output::Preview(&mut |_, _| Err(Error::new("storage_failed", "disk full"))),
        |event| {
            events.push(event);
            Ok(())
        },
    )
    .unwrap_err();
    assert_eq!(error.code, "storage_failed");
    assert_eq!(events, [Event::Rendering]);
}

#[test]
fn fine_edit_moves_one_homework_character_and_exports_the_same_pages() {
    use fine_edit::{Adjustment, Adjustments};

    let cancel = Cancellation::default();
    let mut request = request("Wave 中文");
    request.params.fine_edit = true;
    request.params.full_preview = true;
    request.params.layout_style = LayoutStyle::Homework;
    request.params.underlined = true;

    let layers = |request: &RenderRequest| {
        let mut layers = Vec::new();
        generation::generate(
            request,
            &cancel,
            Output::InkLayers(&mut |_, page| {
                layers.push(page);
                Ok(())
            }),
            |_| Ok(()),
        )
        .unwrap();
        layers
    };
    let page_images = |request: &RenderRequest| {
        let mut images = Vec::new();
        render(request, &cancel, |_, page| {
            images.push(page);
            Ok(())
        })
        .unwrap();
        images
    };
    assert_eq!(
        layers(&request)[0].fine.as_ref().unwrap().source_ranges[..4],
        [Some([0, 1]), Some([1, 2]), Some([2, 3]), Some([3, 4])]
    );
    request.text = "Wave 中文\n---\nWave 中文".into();
    let before = page_images(&request);
    let preview = layers(&request);
    assert_eq!(preview.len(), 2);
    let fine = preview[0].fine.as_ref().unwrap();
    assert_eq!(fine.glyphs.len(), 6);
    assert!(preview[1].fine.as_ref().unwrap().glyphs[0][0] > fine.glyphs[5][0]);
    let [id, x, y, width, height, ..] = fine.glyphs[0];
    request.params.fine_edits = Some(Adjustments {
        key: fine.key.clone(),
        glyphs: vec![Adjustment {
            id: id as u32,
            dx: 90,
            dy: 49,
            scale: 115,
            angle: 12,
            opacity: 83,
            opacity_ramp: Some(fine_edit::OpacityRamp([[15, 30], [75, 90]])),
            color: Some([167, 12, 36]),
            thickness: 7,
            warp: Some([1., 0., 0., 0., 1., 0., 0.004, 0.]),
            softness: 4,
        }],
    });
    let after = page_images(&request);
    assert_eq!(before[1], after[1]);
    assert_ne!(before[0], after[0]);
    assert_eq!(layers(&request)[0].paper, preview[0].paper);
    assert!(
        after[0]
            .enumerate_pixels()
            .any(|(px, py, p)| { px as i32 > x + width && py as i32 > y + height && p[0] > p[1] })
    );
    let mut zip = Cursor::new(vec![]);
    generation::generate(&request, &cancel, Output::Zip(&mut zip), |_| Ok(())).unwrap();
    let mut archive = zip::ZipArchive::new(zip).unwrap();
    for (index, image) in after.iter().enumerate() {
        let mut bytes = vec![];
        archive
            .by_name(&format!("{index}.png"))
            .unwrap()
            .read_to_end(&mut bytes)
            .unwrap();
        assert_eq!(image::load_from_memory(&bytes).unwrap().to_rgba8(), *image);
    }
    let mut pdf = vec![];
    generation::generate(&request, &cancel, Output::Pdf(&mut pdf), |_| Ok(())).unwrap();
    let mut expected = export::PdfExport::lossless();
    for image in &after {
        expected.add(image).unwrap();
    }
    assert!(pdf == expected.finish(), "精细编辑 PDF 应嵌入无损页面");

    request.params.fine_edits.as_mut().unwrap().key = "0".repeat(64);
    assert_eq!(before, page_images(&request));
}

#[test]
fn saved_fine_layout_key_only_preview_matches_full_edits_geometry() {
    use handwriting_core::fine_edit::{Adjustment, Adjustments};
    use sha2::{Digest, Sha256};
    let mut request = request("旧表格");
    request.params.fine_edit = true;
    let mut hash = Sha256::new();
    hash.update(b"panache-fine-2\0");
    hash.update(request.text.as_bytes());
    hash.update([0, 0, 0]);
    let legacy_key = format!("{:x}", hash.finalize());
    let layers = |req: &RenderRequest| {
        let mut result = None;
        generation::generate(
            req,
            &Cancellation::default(),
            Output::InkLayers(&mut |_, page| {
                result = page.fine;
                Ok(())
            }),
            |_| Ok(()),
        )
        .unwrap();
        result.unwrap()
    };
    assert_ne!(layers(&request).key, legacy_key);
    request.params.fine_edits = Some(Adjustments {
        key: legacy_key.clone(),
        glyphs: vec![],
    });
    let preview = layers(&request);
    request
        .params
        .fine_edits
        .as_mut()
        .unwrap()
        .glyphs
        .push(Adjustment {
            id: 0,
            dx: 14,
            dy: 12,
            scale: 100,
            angle: 0,
            opacity: 100,
            opacity_ramp: None,
            color: None,
            thickness: 0,
            softness: 0,
            warp: None,
        });
    let full = layers(&request);
    assert_eq!(preview.key, legacy_key);
    assert_eq!(full.key, preview.key);
    assert_eq!(full.glyphs, preview.glyphs);
}

#[test]
fn photo_camera_tags_and_manual_fallback_survive_page_exports() {
    use base64::{Engine, engine::general_purpose::STANDARD};
    use exif::{Field, In, Reader, Tag, Value, experimental::Writer};
    use image::ImageEncoder;
    let mut source = Cursor::new(vec![]);
    let mut writer = Writer::new();
    let fields = [
        (Tag::Model, Value::Ascii(vec![b"Source phone".to_vec()])),
        (Tag::ExposureTime, Value::Rational(vec![(1, 125).into()])),
        (Tag::Orientation, Value::Short(vec![6])),
        (
            Tag::BodySerialNumber,
            Value::Ascii(vec![b"private serial".to_vec()]),
        ),
        (Tag::GPSLongitudeRef, Value::Ascii(vec![b"E".to_vec()])),
    ]
    .map(|(tag, value)| Field {
        tag,
        value,
        ifd_num: In::PRIMARY,
    });
    for f in &fields {
        writer.push_field(f);
    }
    writer.write(&mut source, false).unwrap();
    let mut jpeg = Vec::new();
    let mut encoder = image::codecs::jpeg::JpegEncoder::new(&mut jpeg);
    encoder.set_exif_metadata(source.into_inner()).unwrap();
    encoder
        .encode_image(&image::RgbImage::from_pixel(180, 240, image::Rgb([240; 3])))
        .unwrap();

    let mut req = request("hello\n---\nworld");
    req.background = Some(jpeg);
    req.params.preview = false;
    req.params.camera.camera_model = Some("Ignored model".into());
    req.params.camera.camera_iso = Some(400);
    let cancel = Cancellation::default();
    let mut pages = vec![];
    generation::generate(
        &req,
        &cancel,
        Output::Preview(&mut |_, page| {
            pages.push(page);
            Ok(())
        }),
        |_| Ok(()),
    )
    .unwrap();
    assert_eq!(pages.len(), 2);
    let verify = |exif: exif::Exif| {
        let field = |tag| &exif.get_field(tag, In::PRIMARY).unwrap().value;
        assert!(matches!(field(Tag::Model), Value::Ascii(v) if v[0] == b"Source phone"));
        assert_eq!(field(Tag::PhotographicSensitivity).get_uint(0), Some(400));
        assert!(
            matches!(field(Tag::ExposureTime), Value::Rational(v) if (v[0].num, v[0].denom) == (1, 125))
        );
        assert!(
            matches!(field(Tag::ImageDescription), Value::Ascii(v) if v[0].ends_with(b"User supplied: ISO."))
        );
        for tag in [
            Tag::Orientation,
            Tag::GPSLongitudeRef,
            Tag::BodySerialNumber,
        ] {
            assert!(exif.get_field(tag, In::PRIMARY).is_none());
        }
    };
    let mut zip = Cursor::new(vec![]);
    generation::generate(&req, &cancel, Output::Zip(&mut zip), |_| Ok(())).unwrap();
    let mut zip = zip::ZipArchive::new(zip).unwrap();
    for (index, page) in pages.iter().enumerate() {
        verify(
            Reader::new()
                .read_from_container(&mut Cursor::new(page))
                .unwrap(),
        );
        let mut archived = vec![];
        zip.by_index(index)
            .unwrap()
            .read_to_end(&mut archived)
            .unwrap();
        assert_eq!(&archived, page);
    }
    let mut pdf = vec![];
    generation::generate(&req, &cancel, Output::Pdf(&mut pdf), |_| Ok(())).unwrap();
    let doc = pdf_extract::Document::load_mem(&pdf).unwrap();
    let info_id = doc.trailer.get(b"Info").unwrap().as_reference().unwrap();
    let info = doc.get_dictionary(info_id).unwrap();
    let subject = pdf_extract::decode_text_string(info.get(b"Subject").unwrap()).unwrap();
    assert!(subject.contains("Source phone") && subject.contains("User supplied: ISO."));
    req.params.ink_layers = true;
    generation::generate(
        &req,
        &cancel,
        Output::InkLayers(&mut |_, page| {
            verify(
                Reader::new()
                    .read_raw(STANDARD.decode(page.camera_exif.unwrap()).unwrap())
                    .unwrap(),
            );
            Ok(())
        }),
        |_| Ok(()),
    )
    .unwrap();
}

#[test]
fn table_clearance_keeps_its_pagination_at_every_pen_opacity() {
    let mut req = request("⟦ X | 0  1 ; ── ; P | ⅓  ⅔ ⟧\n草草草草草");
    req.params.height = Some(160);
    req.params.seed = 0;
    req.params.perturb_x_sigma = 1.5;
    req.params.perturb_y_sigma = 18.;
    req.params.perturb_theta_sigma = 0.35;
    for opacity in [255, 8, 0] {
        req.params.fill[3] = opacity;
        let count = render::count_pages(&req, &Cancellation::default()).unwrap();
        assert_eq!(count, 2, "pen opacity {opacity}");
    }
}

#[test]
fn fine5_replays_the_unit_strokes_and_page_pixels_from_pr_95() {
    use sha2::{Digest, Sha256};
    let mut req = request("kΩμF");
    req.params.seed = 2;
    req.params.fine_edit = true;
    let mut key = Sha256::new();
    key.update(b"panache-fine-5\0");
    key.update(req.text.as_bytes());
    key.update([0; 3]);
    let key = format!("{:x}", key.finalize());
    req.params.fine_edits = Some(fine_edit::Adjustments {
        key: key.clone(),
        glyphs: vec![fine_edit::Adjustment {
            id: 2,
            dx: 5,
            dy: -3,
            scale: 110,
            angle: 7,
            opacity: 80,
            opacity_ramp: None,
            color: None,
            thickness: 0,
            softness: 0,
            warp: None,
        }],
    });
    let cancel = Cancellation::default();
    let (actual_key, glyphs) = fine_edit::inspect_page(&req, 1, &cancel).unwrap();
    assert_eq!(actual_key, key);
    assert_eq!(
        glyphs
            .iter()
            .map(|g| (g.id, g.bounds, g.baseline))
            .collect::<Vec<_>>(),
        [
            (0, [6, 25, 19, 26], 46),
            (1, [19, 23, 26, 28], 46),
            (2, [39, 29, 22, 29], 46),
            (3, [55, 24, 21, 27], 46),
        ]
    );
    // Raw RGBA from the same request on 1881df06, independent of PNG compression.
    assert_eq!(
        render(&req, &cancel, |_, page| {
            assert_eq!(
                format!("{:x}", Sha256::digest(page.as_raw())),
                "dd5f1eb5cb18cd02d3d3d69b5276ef0875d909337cbfa38d0689e87a6b70e93c"
            );
            Ok(())
        })
        .unwrap(),
        1
    );
}

#[test]
fn fine6_replays_adjusted_set_notation_pixel_for_pixel() {
    use sha2::{Digest, Sha256};
    let mut req = request("C∪{a} ⊆ B");
    req.fonts = FontBook::new(
        &std::fs::read(root().join("assets/font_assets/李国夫手写体.ttf")).unwrap(),
        &[std::fs::read(root().join("assets/font_assets/霞鹜文楷.ttf")).unwrap()],
    )
    .unwrap();
    req.params.fine_edit = true;
    // Captured with a translated, resized and rotated union on v1.23.0 (67280c86).
    let key = "35be3824036a0f0314cf56a80bc89538716a153becb187af544ce57f84d8d8c6";
    req.params.fine_edits = Some(fine_edit::Adjustments {
        key: key.into(),
        glyphs: vec![fine_edit::Adjustment {
            id: 1,
            dx: 3,
            dy: -2,
            scale: 115,
            angle: 4,
            opacity: 85,
            opacity_ramp: None,
            color: None,
            thickness: 0,
            softness: 0,
            warp: None,
        }],
    });
    let cancel = Cancellation::default();
    let (saved_key, glyphs) = fine_edit::inspect_page(&req, 1, &cancel).unwrap();
    assert_eq!(saved_key, key);
    assert_eq!(
        glyphs
            .into_iter()
            .map(|g| (g.id, g.bounds, g.baseline))
            .collect::<Vec<_>>(),
        [
            (0, [6, 33, 20, 17], 46),
            (1, [20, 26, 24, 25], 46),
            (2, [38, 26, 15, 28], 46),
            (3, [47, 32, 17, 18], 46),
            (4, [58, 26, 15, 28], 46),
            (6, [74, 24, 26, 26], 46),
            (8, [101, 27, 19, 24], 46),
        ]
    );
    assert_eq!(
        render(&req, &cancel, |_, page| {
            assert_eq!(
                format!("{:x}", Sha256::digest(page.as_raw())),
                "a5aaa4b6d5c2bddb673592ed0b1b7ccbf049fd3221a9a0e67c6787beabdee1cd"
            );
            Ok(())
        })
        .unwrap(),
        1
    );
}

#[test]
fn saved_math_drafts_replay_fraction_radical_and_greek_together() {
    use sha2::{Digest, Sha256};

    let mut req = request("∃ξ ∈ A, ζ=(1)/(∛(ξ+√(ν²+1)))\nxₙ=Σ");
    req.fonts = FontBook::new(
        &std::fs::read(root().join("assets/font_assets/李国夫手写体.ttf")).unwrap(),
        &[std::fs::read(root().join("assets/font_assets/霞鹜文楷.ttf")).unwrap()],
    )
    .unwrap();
    req.params.width = Some(430);
    req.params.height = Some(250);
    req.params.line_spacing = 70.;
    req.params.fine_edit = true;
    let cancel = Cancellation::default();

    // Captured on 4d7a0691 when replaying neat Fine11 and loose Fine18 keys.
    // Check the edited quantifier, the adjacent xi, the nested fraction, and
    // sigma on the following line. The hash covers the full page after edits.
    for (style, key, expected_bounds, expected_rgba) in [
        (
            MathWritingStyle::Neat,
            "5562ad74c2da7ebf0a27f04433aaaf962932f12ed30b7dde62948b80955ef2cc",
            [
                (0, [6, 59, 22, 25], 80),
                (1, [22, 59, 18, 30], 80),
                (10, [118, 56, 96, 46], 80),
                (15, [41, 131, 23, 24], 150),
            ],
            "3325bce82e0bdfb5f2e66d9e88fd8f5d96f2666a79da81ff5b1cd7852418be6c",
        ),
        (
            MathWritingStyle::Loose,
            "800b9c44d1ec28b9fca9ae6cdf3c7bfc16232c4fa2208371ac968e345adb4d61",
            [
                (0, [6, 63, 20, 22], 80),
                (1, [20, 62, 17, 27], 80),
                (10, [112, 56, 88, 48], 80),
                (15, [40, 133, 22, 22], 150),
            ],
            "6c2a8b0ce54312bb175b16c64013bd84ca38d000c99d86cc33e8fb11a36920a6",
        ),
    ] {
        req.params.math_writing_style = style;
        req.params.fine_edits = Some(fine_edit::Adjustments {
            key: key.into(),
            glyphs: vec![fine_edit::Adjustment {
                id: 0,
                dx: 5,
                dy: -2,
                scale: 110,
                angle: 4,
                opacity: 100,
                opacity_ramp: None,
                color: None,
                thickness: 0,
                softness: 0,
                warp: None,
            }],
        });
        let (saved_key, items) = fine_edit::inspect_page(&req, 1, &cancel).unwrap();
        assert_eq!(saved_key, key, "{style:?}");
        assert_eq!(
            items
                .into_iter()
                .filter(|g| matches!(g.id, 0 | 1 | 10 | 15))
                .map(|g| (g.id, g.bounds, g.baseline))
                .collect::<Vec<_>>(),
            expected_bounds,
            "{style:?}"
        );
        assert_eq!(
            render(&req, &cancel, |_, page| {
                assert_eq!(
                    format!("{:x}", Sha256::digest(page.as_raw())),
                    expected_rgba,
                    "{style:?}"
                );
                Ok(())
            })
            .unwrap(),
            1
        );
    }
}

#[test]
fn saved_boxes_replay_their_original_bounds_and_edited_pixels() {
    use fine_edit::{Adjustment, Adjustments, OpacityRamp};
    use sha2::{Digest, Sha256};

    let boxes = "⟦ box: 0.25 ⟧ ⟦ box[dashed]: x² ⟧\n⟦ box[double]: (1)/(2) ⟧";
    let with_root = format!("{boxes} √(y)");
    // Captured on 82481af4 in neat Fine11/Fine14 and loose Fine19.
    for (text, style, key, bounds_hash, page_hash) in [
        (
            boxes,
            MathWritingStyle::Neat,
            "98d3bf0c4cfc86f5f887d274765508d44250e8e040606327a5636af8b09ece85",
            "0610279d277932d9cbefceaaddf34fa4e609210571c1429ffe021df828d7a8b4",
            "1cd6c953ffb26f0b143443d922b3937bd5bbd5e6ef63c88fdfef2e300ff00753",
        ),
        (
            &with_root,
            MathWritingStyle::Neat,
            "6e2eeb13c0aec03f0066e6f847f48f8fe235063b554c293014e3d601a32cf38f",
            "fba908c51525e1083db1d14dff842419afeff37a152853d3a86c89079b1d9bc7",
            "a08ea6a93bf7a425766c54cdf3adbac1f330435b5af8e7edd5ffbc1ebbe78372",
        ),
        (
            &with_root,
            MathWritingStyle::Loose,
            "d89070aa776012a564b4f30413e9becbea3cd21b37c3acb925f0db376330dd8f",
            "7f4942872bf3a6d1a921130dbe0f541154ef6808efe5895c701c506af2d77316",
            "98f0ba22adf29301aedfd3a23b438c2df947ba7c0f34106c6a4ac20bdb479182",
        ),
    ] {
        let mut req = request(text);
        req.params = Parameters {
            math_writing_style: style,
            fine_edit: true,
            font_size: 40.,
            line_spacing: 66.,
            width: Some(440),
            height: Some(190),
            left_margin: 12.,
            right_margin: 12.,
            top_margin: 12.,
            bottom_margin: 12.,
            perturb_x_sigma: 1.,
            perturb_y_sigma: 1.,
            perturb_theta_sigma: 0.025,
            seed: 23,
            ..req.params
        };
        let cancel = Cancellation::default();
        assert_ne!(fine_edit::inspect_page(&req, 1, &cancel).unwrap().0, key);
        req.params.fine_edits = Some(Adjustments {
            key: key.into(),
            glyphs: vec![],
        });
        let (saved_key, bounds) = fine_edit::inspect_page(&req, 1, &cancel).unwrap();
        assert_eq!(saved_key, key);
        let geometry: Vec<_> = bounds
            .iter()
            .map(|g| (g.id, g.bounds, g.baseline, g.source_utf16))
            .collect();
        assert_eq!(
            format!(
                "{:x}",
                Sha256::digest(serde_json::to_vec(&geometry).unwrap())
            ),
            bounds_hash,
            "{style:?} {geometry:?}"
        );
        req.params
            .fine_edits
            .as_mut()
            .unwrap()
            .glyphs
            .push(Adjustment {
                id: bounds[0].id,
                dx: 3,
                dy: -2,
                scale: 110,
                angle: 7,
                opacity: 90,
                opacity_ramp: Some(OpacityRamp([[0, 65], [100, 100]])),
                color: None,
                thickness: 0,
                softness: 0,
                warp: None,
            });
        assert_eq!(
            render(&req, &cancel, |_, page| {
                assert_eq!(
                    format!("{:x}", Sha256::digest(page.as_raw())),
                    page_hash,
                    "{style:?}"
                );
                Ok(())
            })
            .unwrap(),
            1
        );
    }
}

#[test]
fn fine4_drafts_keep_font_greek_geometry() {
    use fine_edit::Adjustments;
    use sha2::{Digest, Sha256};
    let mut req = request("kΩμF");
    req.params.fine_edit = true;
    req.params.seed = 2;
    let geometry = |req: &RenderRequest| {
        let (key, items) = fine_edit::inspect_page(req, 1, &Cancellation::default()).unwrap();
        let items: Vec<_> = items
            .into_iter()
            .map(|g| (g.id, g.bounds, g.baseline))
            .collect();
        (key, items)
    };
    let (current_key, current) = geometry(&req);
    let mut hash = Sha256::new();
    hash.update(b"panache-fine-4\0");
    hash.update(req.text.as_bytes());
    hash.update([0; 3]);
    let key = format!("{:x}", hash.finalize());
    assert_ne!(current_key, key);
    req.params.fine_edits = Some(Adjustments {
        key: key.clone(),
        glyphs: vec![],
    });
    let (saved_key, saved) = geometry(&req);
    assert_eq!(saved_key, key);
    // Golden paper coordinates from 4d84ca2, before Ω and μ were hand-drawn.
    assert_eq!(
        saved,
        [
            (0, [6, 25, 19, 26], 46),
            (1, [19, 24, 24, 27], 46),
            (2, [37, 30, 21, 25], 46),
            (3, [52, 24, 21, 27], 46),
        ]
    );
    // Fine6 preserves WenKai’s native Greek glyphs, as Fine4 did.
    assert_eq!(saved, current);
}

#[test]
fn saved_keys_reopen_their_original_tile_coordinates() {
    use fine_edit::Adjustments;
    use sha2::{Digest, Sha256};
    let mut req = request("京A。\n⟦ X | 0  1 ; ── ; P | ⅓  ⅔ ⟧\n草e");
    req.params.fine_edit = true;
    req.params.height = Some(340);
    req.params.seed = 2;
    req.params.perturb_x_sigma = 1.5;
    req.params.perturb_y_sigma = 6.;
    req.params.perturb_theta_sigma = 0.25;
    for version in ["panache-fine-2", "panache-fine-3"] {
        let mut hash = Sha256::new();
        hash.update(version.as_bytes());
        hash.update([0]);
        hash.update(req.text.as_bytes());
        hash.update([0; 3]);
        let key = format!("{:x}", hash.finalize());
        req.params.fine_edits = Some(Adjustments {
            key: key.clone(),
            glyphs: vec![],
        });
        let (actual_key, items) =
            fine_edit::inspect_page(&req, 1, &Cancellation::default()).unwrap();
        assert_eq!(actual_key, key);
        let geometry: Vec<_> = items
            .into_iter()
            .map(|g| (g.id, g.bounds, g.baseline))
            .collect();
        // Golden paper coordinates from 56239e8, before mask coverage changed the crop.
        // The tilted table pushes the next line down only under fine-3.
        let dy = if version == "panache-fine-3" { 17 } else { 0 };
        assert_eq!(
            geometry,
            [
                (0, [10, 21, 26, 37], 46),
                (1, [31, 29, 24, 25], 46),
                (2, [52, 42, 15, 15], 46),
                (4, [-2, 53, 107, 118], 100),
                (6, [6, 150 + dy, 31, 29], 173 + dy),
                (7, [30, 161 + dy, 22, 20], 173 + dy),
            ]
        );
    }
}

#[test]
fn saved_diagram_sources_keep_their_original_glyph_ids() {
    use sha2::{Digest, Sha256};
    for text in [
        r"\begin{circuitikz}\draw (0,0) to[ammeter] (2,0);\end{circuitikz}
Z",
        r"\begin{circuitikz}[flowchart]\draw (0,0) node[ellipse]{Start};\end{circuitikz}
Z",
        r"\begin{circuitikz}\draw[domain=-2:2] plot (\x,{\x^2});\end{circuitikz}
Z",
    ] {
        let mut req = request(text);
        req.params.width = Some(920);
        req.params.height = Some(480);
        req.params.fine_edit = true;
        req.params.english_spacing = false;
        let inspect = |req: &RenderRequest| {
            fine_edit::inspect_page(req, 1, &Cancellation::default()).unwrap()
        };
        let (current_key, current) = inspect(&req);
        assert_eq!(current.len(), 2);
        assert!(current[0].is_native_diagram);
        let tail = (text.len() - 1) as u32;
        for prefix in ["panache-fine-11", "panache-fine-21"] {
            let key = format!(
                "{:x}",
                Sha256::digest([prefix.as_bytes(), &[0], text.as_bytes(), &[0; 3]].concat())
            );
            assert_ne!(key, current_key);
            req.params.fine_edits = Some(fine_edit::Adjustments {
                key: key.clone(),
                glyphs: vec![],
            });
            let (saved_key, old) = inspect(&req);
            assert_eq!(saved_key, key);
            assert!(old.iter().all(|g| !g.is_native_diagram));
            let z = old.last().unwrap();
            assert_eq!(z.id, tail);
            assert_eq!(z.source_utf16, Some([tail, tail + 1]));
        }
    }
}

#[test]
fn mixed_math_replays_only_the_diagrams_supported_by_the_saved_edition() {
    use sha2::{Digest, Sha256};

    let meter = r"\begin{circuitikz}\draw (0,0) to[ammeter] (2,0);\end{circuitikz}";
    let flow = r"\begin{circuitikz}[flowchart]\draw (0,0) node[ellipse]{Start};\end{circuitikz}";
    let plot = r"\begin{circuitikz}\draw[domain=-1:1] plot (\x,{\x^2});\end{circuitikz}";
    let text = format!("{meter}\n{flow}\n{plot}\nZ\n⇌⇋κϰ∇∂ℏ");
    let mut req = request(&text);
    req.params.width = Some(1400);
    req.params.height = Some(1100);
    req.params.fine_edit = true;
    req.params.english_spacing = false;
    let inspect =
        |req: &RenderRequest| fine_edit::inspect_page(req, 1, &Cancellation::default()).unwrap();
    let key = |version: u8| {
        let prefix = format!("panache-fine-{version}\0");
        format!(
            "{:x}",
            Sha256::digest([prefix.as_bytes(), text.as_bytes(), &[0; 3]].concat())
        )
    };
    let diagrams = |tiles: &[fine_edit::GlyphBounds]| {
        tiles
            .iter()
            .filter(|g| g.is_native_diagram)
            .map(|g| g.id)
            .collect::<Vec<_>>()
    };
    let (mixed, tiles) = inspect(&req);
    assert_eq!(mixed, key(28));
    assert_eq!(diagrams(&tiles), [0, 2, 4]);
    assert_eq!(tiles[3].id, 6);
    for version in 22..=28 {
        req.params.fine_edits = Some(fine_edit::Adjustments {
            key: key(version),
            glyphs: vec![],
        });
        let (saved, replay) = inspect(&req);
        assert_eq!(saved, key(version));
        // A supported diagram occupies one node. An unsupported block retains
        // every source character, so the Z following all three keeps its old id.
        let mut expected = vec![];
        let mut z = 0;
        for (introduced, block) in [(23, meter), (24, flow), (27, plot)] {
            if version == introduced || version == 28 {
                expected.push(z);
                z += 1;
            } else {
                z += block.len() as u32;
            }
            z += 1; // newline
        }
        assert_eq!(diagrams(&replay), expected, "Fine{version}");
        assert!(
            replay.iter().any(|g| g.id == z && g.is_text),
            "Fine{version}"
        );
        if version == 28 {
            assert_eq!(replay[3].bounds, tiles[3].bounds);
        }
    }
}

#[test]
fn fine7_replays_circuit_source_and_its_adjusted_tail() {
    use sha2::{Digest, Sha256};

    let mut req = request(concat!(
        "RC low-pass filter\n\n",
        "\\begin{circuitikz}\n",
        r"\draw (0,0) to[V,l=$U_s$] (0,3) to[R,l=$\qty{4.7}{\kilo\ohm}$] (4,3) node[right]{$U_o$} to[C,l_=$\qty{10}{\micro\farad}$] (4,0) -- (0,0) node[ground]{};",
        "\n\\end{circuitikz}\n\n",
        "Resistance / capacitance",
    ));
    let primary =
        FontBook::load(&std::fs::read(root().join("assets/font_assets/李国夫手写体.ttf")).unwrap())
            .unwrap();
    req.fonts = FontBook::with_text_fallbacks(primary, &req.text, |name| {
        Ok(Some(FontBook::load(
            &std::fs::read(root().join("assets/font_assets").join(name)).unwrap(),
        )?))
    })
    .unwrap();
    let fields = [
        ("seed", "20261202"),
        ("font_size", "52"),
        ("line_spacing", "77"),
        ("width", "1100"),
        ("height", "920"),
        ("left_margin", "65"),
        ("right_margin", "65"),
        ("top_margin", "60"),
        ("bottom_margin", "60"),
        ("strikethrough_probability", "0"),
        ("font_size_sigma", "0.026"),
        ("word_spacing_sigma", "0.04"),
        ("perturb_x_sigma", "0.25"),
        ("perturb_y_sigma", "0.25"),
        ("perturb_theta_sigma", "0.012"),
        ("english_spacing", "false"),
        ("fine_edit", "true"),
    ]
    .into_iter()
    .map(|(key, value)| (key.into(), value.into()))
    .collect();
    req.params = Parameters::from_form(&fields).unwrap();

    let cancel = Cancellation::default();
    let (_, current) = fine_edit::inspect_page(&req, 1, &cancel).unwrap();
    assert_eq!(current.iter().filter(|g| g.is_native_diagram).count(), 1);

    // Key, geometry and pixels captured from e4645dd via the generation API.
    let key = "58e71136afcfbf91218c5c28da31d1dbe441efa7a4b7361554967563700f6173";
    req.params.fine_edits = Some(fine_edit::Adjustments {
        key: key.into(),
        glyphs: [(81, 19, -8), (210, -16, 10)]
            .map(|(id, dx, dy)| fine_edit::Adjustment {
                id,
                dx,
                dy,
                scale: 100,
                angle: 0,
                opacity: 100,
                opacity_ramp: None,
                color: None,
                thickness: 0,
                softness: 0,
                warp: None,
            })
            .into(),
    });
    let (saved_key, old) = fine_edit::inspect_page(&req, 1, &cancel).unwrap();
    assert_eq!(saved_key, key);
    assert_eq!(old.len(), 213);
    assert!(old.iter().all(|g| !g.is_native_diagram));
    for (id, span, bounds) in [
        (81, [81, 82], [893, 339, 33, 33]),
        (210, [210, 211], [60, 792, 31, 43]),
    ] {
        let glyph = old.iter().find(|g| g.id == id).unwrap();
        assert_eq!(glyph.source_utf16, Some(span));
        assert_eq!(glyph.bounds, bounds);
    }

    let page = |req: &RenderRequest| {
        let mut png = None;
        generation::generate(
            req,
            &cancel,
            Output::Preview(&mut |_, data| {
                assert!(png.replace(data).is_none());
                Ok(())
            }),
            |_| Ok(()),
        )
        .unwrap();
        image::load_from_memory(&png.unwrap()).unwrap().to_rgba8()
    };
    let adjusted = page(&req);
    assert_eq!(
        format!("{:x}", Sha256::digest(adjusted.as_raw())),
        "1314c2848da42cfb964617ab2ed6b9673ba5e442e23932432238b67705457292"
    );
    req.params.fine_edits.as_mut().unwrap().glyphs.pop();
    let without_tail = page(&req);
    assert_eq!(
        adjusted
            .pixels()
            .zip(without_tail.pixels())
            .filter(|(a, b)| a != b)
            .count(),
        828
    );
}

#[test]
fn saved_fine9_circuit_keeps_spacing_ids_and_source_ranges() {
    use sha2::{Digest, Sha256};
    let implicit = r"$100\,\mathrm{\mu F}$";
    let document = |label: &str| {
        format!(
            "Before\n\\begin{{circuitikz}}\\draw (0,0) to[C,l={{{label}}}] (4,0);\\end{{circuitikz}}\nAfter"
        )
    };
    let mut saved = request(&document(implicit));
    saved.params.width = Some(794);
    saved.params.height = Some(500);
    saved.params.fine_edit = true;
    saved.params.english_spacing = false;
    let cancel = Cancellation::default();
    let (_, fresh) = fine_edit::inspect_page(&saved, 1, &cancel).unwrap();
    let drawing_id = fresh.iter().find(|g| g.is_native_diagram).unwrap().id;
    let tail_id = fresh.iter().find(|g| g.id > drawing_id).unwrap().id;
    assert_eq!((drawing_id, tail_id), (7, 9));
    let edits = |text: &str| fine_edit::Adjustments {
        key: format!(
            "{:x}",
            Sha256::digest([b"panache-fine-9\0".as_slice(), text.as_bytes(), &[0; 3]].concat())
        ),
        glyphs: [(drawing_id, 8, 4), (tail_id, -5, 9)]
            .into_iter()
            .map(|(id, dx, dy)| fine_edit::Adjustment {
                id,
                dx,
                dy,
                scale: 100,
                angle: 0,
                opacity: 100,
                opacity_ramp: None,
                color: None,
                thickness: 0,
                softness: 0,
                warp: None,
            })
            .collect(),
    };
    saved.params.fine_edits = Some(edits(&saved.text));
    let (key, old) = fine_edit::inspect_page(&saved, 1, &cancel).unwrap();
    assert_eq!(key, saved.params.fine_edits.as_ref().unwrap().key);
    let ids_and_ranges = |items: &[fine_edit::GlyphBounds]| {
        items
            .iter()
            .map(|g| (g.id, g.source_utf16))
            .collect::<Vec<_>>()
    };
    assert_eq!(ids_and_ranges(&old), ids_and_ranges(&fresh));
    // Atomic drawings disable source ranges for the entire mixed document.
    assert!(old.iter().all(|g| g.source_utf16.is_none()));
    let page = |req: &RenderRequest| {
        let mut image = None;
        assert_eq!(
            render(req, &cancel, |_, page| {
                image = Some(page);
                Ok(())
            })
            .unwrap(),
            1
        );
        image.unwrap()
    };
    let adjusted = page(&saved);
    let mut explicit = request(&document(r"$100\,\mathrm{\mu\ F}$"));
    explicit.params = saved.params.clone();
    explicit.params.fine_edits = Some(edits(&explicit.text));
    assert_eq!(adjusted, page(&explicit));
    saved.params.fine_edits.as_mut().unwrap().glyphs.pop();
    assert_ne!(adjusted, page(&saved));
}
