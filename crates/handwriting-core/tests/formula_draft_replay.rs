//! Baseline renderings with real glyph adjustments, captured before parser or pen changes.
use handwriting_core::{
    Cancellation, FontBook, Limits, MathWritingStyle, Parameters, RenderRequest,
    fine_edit::{self, Adjustment, Adjustments},
    render,
};
use sha2::{Digest, Sha256};
use std::{fs, path::PathBuf};

#[test]
fn saved_formula_drafts_keep_their_original_edited_pixels_and_bounds() {
    replay(
        include_str!("fixtures/formula-draft-ac98831.json"),
        |source, style| style == MathWritingStyle::Neat || source.contains("bmatrix"),
    );
}

#[test]
fn saved_slash_scripts_keep_their_original_edited_pixels_and_bounds() {
    replay(
        include_str!("fixtures/formula-slash-scripts-e8b58234.json"),
        |_, _| true,
    );
}

fn replay(fixture: &str, expects_new_key: impl Fn(&str, MathWritingStyle) -> bool) {
    let records: Vec<serde_json::Value> = serde_json::from_str(fixture).unwrap();
    let font_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/font_assets");
    let primary = FontBook::load(&fs::read(font_dir.join("云烟体.ttf")).unwrap()).unwrap();
    for record in records {
        let source = record["source"].as_str().unwrap();
        let style: MathWritingStyle = serde_json::from_value(record["style"].clone()).unwrap();
        let fonts = FontBook::with_text_fallbacks(primary.clone(), source, |name| {
            Ok(Some(FontBook::load(
                &fs::read(font_dir.join(name)).unwrap(),
            )?))
        })
        .unwrap();
        let mut request = RenderRequest {
            text: source.into(),
            fonts,
            background: None,
            extra_backgrounds: Vec::new(),
            limits: Limits::default(),
            params: Parameters {
                fine_edit: true,
                math_writing_style: style,
                font_size: 36.,
                line_spacing: 64.,
                width: Some(700),
                height: Some(500),
                left_margin: 25.,
                right_margin: 25.,
                top_margin: 25.,
                bottom_margin: 25.,
                seed: 23,
                ..Parameters::default()
            },
        };
        let cancel = Cancellation::default();
        let key = record["key"].as_str().unwrap();
        let fresh = fine_edit::inspect_page(&request, 1, &cancel).unwrap().0;
        if expects_new_key(source, style) {
            assert_ne!(
                fresh, key,
                "new formula rendering requires a new adjustment key: {source}"
            );
        } else {
            assert_eq!(fresh, key, "unaffected loose roots keep their key");
        }
        request.params.fine_edits = Some(Adjustments {
            key: key.into(),
            glyphs: vec![],
        });
        let (saved, bounds) = fine_edit::inspect_page(&request, 1, &cancel).unwrap();
        assert_eq!(saved, key);
        let geometry: Vec<_> = bounds
            .iter()
            .map(|g| (g.id, g.bounds, g.baseline, g.source_utf16))
            .collect();
        assert_eq!(
            format!(
                "{:x}",
                Sha256::digest(serde_json::to_vec(&geometry).unwrap())
            ),
            record["geometry_sha256"].as_str().unwrap(),
            "{style:?}: {source}"
        );
        request
            .params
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
                opacity_ramp: None,
                color: None,
                thickness: 0,
                softness: 0,
                warp: None,
            });
        let mut pages = vec![];
        render(&request, &cancel, |_, page| {
            pages.push(format!("{:x}", Sha256::digest(page.as_raw())));
            Ok(())
        })
        .unwrap();
        assert_eq!(
            serde_json::to_value(pages).unwrap(),
            record["pages"],
            "{style:?}: {source}"
        );
    }
}

#[test]
fn cjk_slash_prose_renders_inline_alongside_combined_features() {
    let font_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/font_assets");
    let primary = FontBook::load(&fs::read(font_dir.join("云烟体.ttf")).unwrap()).unwrap();
    let make_request = |text: &str| {
        let fonts = FontBook::with_text_fallbacks(primary.clone(), text, |name| {
            Ok(Some(FontBook::load(
                &fs::read(font_dir.join(name)).unwrap(),
            )?))
        })
        .unwrap();
        RenderRequest {
            text: text.into(),
            fonts,
            background: None,
            extra_backgrounds: Vec::new(),
            limits: Limits::default(),
            params: Parameters {
                fine_edit: true,
                font_size: 36.,
                line_spacing: 64.,
                width: Some(800),
                height: Some(1200),
                left_margin: 25.,
                right_margin: 25.,
                top_margin: 25.,
                bottom_margin: 25.,
                seed: 23,
                ..Parameters::default()
            },
        }
    };
    let cancel = Cancellation::default();

    let pure_request = make_request("输入/输出");
    let (_, pure_bounds) = fine_edit::inspect_page(&pure_request, 1, &cancel).unwrap();
    assert_eq!(pure_bounds.len(), 5);
    assert_eq!(
        pure_bounds
            .iter()
            .map(|g| g.source_utf16)
            .collect::<Vec<_>>(),
        vec![
            Some([0, 1]),
            Some([1, 2]),
            Some([2, 3]),
            Some([3, 4]),
            Some([4, 5]),
        ]
    );
    assert!(
        pure_bounds
            .iter()
            .all(|g| g.baseline == pure_bounds[0].baseline),
        "expected inline slash baseline for pure CJK prose"
    );

    let combined_source = "输入/输出 ⇌ ∂ κ\n\\begin{circuitikz}\\draw (0,0) to[voltmeter] (2,0);\\end{circuitikz}\n\\begin{circuitikz}[flowchart]\\draw (0,0) node[ellipse]{开始};\\end{circuitikz}\n\\begin{circuitikz}\\draw[domain=-1:1] plot (\\x,{\\x^2});\\end{circuitikz}";
    let combined_request = make_request(combined_source);
    let (_, bounds) = fine_edit::inspect_page(&combined_request, 1, &cancel).unwrap();
    assert!(
        bounds.len() >= 11,
        "unexpected glyph count: {}",
        bounds.len()
    );
    assert!(
        bounds[..5].iter().all(|g| g.baseline == bounds[0].baseline),
        "expected inline slash baseline in combined document"
    );
    let mut page_count = 0usize;
    render(&combined_request, &cancel, |_, _| {
        page_count += 1;
        Ok(())
    })
    .unwrap();
    assert!(page_count >= 1);
}
