//! 2026-10-15：直接读取 Dart 符号语义表，确保其全部输出字符进入实际按需备用链而非缺字方框。
use super::*;
use crate::{Cancellation, Limits, Parameters, RenderRequest, render};
use std::{
    collections::{BTreeSet, HashMap},
    path::PathBuf,
    sync::OnceLock,
};

fn fonts() -> &'static HashMap<String, Arc<Font>> {
    static FONTS: OnceLock<HashMap<String, Arc<Font>>> = OnceLock::new();
    FONTS.get_or_init(|| {
        let directory = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/font_assets");
        ["云烟体.ttf"]
            .into_iter()
            .chain(FALLBACK_FONT_NAMES)
            .map(|name| {
                (
                    name.into(),
                    FontBook::load(&std::fs::read(directory.join(name)).unwrap()).unwrap(),
                )
            })
            .collect()
    })
}
fn symbols() -> BTreeSet<char> {
    let source = include_str!("../../../../app/test/latex_symbols_test.dart");
    let table = source
        .split_once("const symbols")
        .unwrap()
        .1
        .split_once("\n};")
        .unwrap()
        .0;
    table
        .lines()
        .filter_map(|line| {
            line.split_once(": '")
                .map(|(_, value)| value.split('\'').next().unwrap())
        })
        .flat_map(str::chars)
        .collect()
}
#[test]
fn every_dart_symbol_resolves_to_real_glyph_and_renders_visible_ink() {
    let symbols = symbols();
    assert!(
        symbols.len() >= 126,
        "the full Dart symbol table must be inspected"
    );
    let text: String = symbols.iter().collect();
    let book = FontBook::with_text_fallbacks(fonts()["云烟体.ttf"].clone(), &text, |name| {
        Ok(fonts().get(name).cloned())
    })
    .unwrap();
    for symbol in symbols {
        let font = book.for_char(symbol);
        assert_ne!(
            font.lookup_glyph_index(symbol),
            0,
            "missing glyph for {symbol}"
        );
        let (_, pixels) = font.rasterize(symbol, 36.);
        assert!(
            pixels.iter().any(|value| *value >= 128),
            "blank glyph for {symbol}"
        );
        let request = RenderRequest {
            text: symbol.to_string(),
            fonts: book.clone(),
            background: None,
            extra_backgrounds: Vec::new(),
            limits: Limits::default(),
            params: Parameters {
                width: Some(180),
                height: Some(150),
                font_size: 36.,
                line_spacing: 50.,
                left_margin: 15.,
                right_margin: 15.,
                top_margin: 15.,
                bottom_margin: 15.,
                font_size_sigma: 0.,
                word_spacing_sigma: 0.,
                line_spacing_sigma: 0.,
                perturb_x_sigma: 0.,
                perturb_y_sigma: 0.,
                perturb_theta_sigma: 0.,
                ink_depth_sigma: 0.,
                strikethrough_probability: 0.,
                preview: false,
                ..Parameters::default()
            },
        };
        let mut ink = false;
        render(&request, &Cancellation::default(), |_, image| {
            ink |= image.pixels().any(|pixel| pixel[0] < 128);
            Ok(())
        })
        .unwrap();
        assert!(ink, "renderer lost scientific symbol {symbol}");
    }
}
#[test]
fn fallback_loading_is_lazy_ordered_and_keeps_selected_primary() {
    let primary = fonts()["云烟体.ttf"].clone();
    let book = FontBook::with_text_fallbacks(
        primary.clone(),
        "abc123 √((a)/(b)) + xₙ² + (AB)⃗",
        |_| panic!("covered text must not load any fallback"),
    )
    .unwrap();
    assert!(Arc::ptr_eq(&book.fonts[0], &primary));
    assert_eq!(book.fonts.len(), 1);
    let rare = symbols()
        .into_iter()
        .find(|symbol| {
            !FRAKTUR_LETTERS.contains(*symbol)
                && primary.lookup_glyph_index(*symbol) == 0
                && FALLBACK_FONT_NAMES[..3]
                    .iter()
                    .all(|name| !visible_glyph(&fonts()[*name], *symbol))
        })
        .expect("fixture must exercise the final fallback");
    let mut loaded = vec![];
    let book = FontBook::with_text_fallbacks(primary.clone(), &rare.to_string(), |name| {
        loaded.push(name.to_owned());
        Ok(fonts().get(name).cloned())
    })
    .unwrap();
    assert_eq!(loaded, FALLBACK_FONT_NAMES);
    assert!(Arc::ptr_eq(&book.fonts[0], &primary));
    assert_ne!(book.for_char(rare).lookup_glyph_index(rare), 0);
    let fraktur_re = FontBook::with_text_fallbacks(primary.clone(), "ℑℜ", |_| {
        panic!("internal fraktur fallback must avoid loading large handwriting fonts")
    })
    .unwrap();
    assert!(visible_glyph(fraktur_re.for_char('ℑ'), 'ℑ'));
    assert!(visible_glyph(fraktur_re.for_char('ℜ'), 'ℜ'));
}

#[test]
fn blackboard_capitals_have_real_ink_without_loading_large_handwriting_fonts() {
    let text = BLACKBOARD_CAPITALS;
    assert_eq!(text.chars().count(), 26);
    assert_eq!(BTreeSet::from_iter(text.chars()).len(), 26);
    let bmp = "ℂℍℕℙℚℝℤ";
    for sample in [text, "ℝ", bmp, "ℝ𝔼", "⟦ ℝ | ℂ ; ── ; ℙ | ℤ ⟧"] {
        let book = FontBook::with_text_fallbacks(fonts()["云烟体.ttf"].clone(), sample, |_| {
            panic!(
                "known internal blackboard capitals must not load large handwriting fonts: {sample}"
            )
        })
        .unwrap();
        for c in sample.chars().filter(|c| BLACKBOARD_CAPITALS.contains(*c)) {
            assert!(
                visible_glyph(book.for_char(c), c),
                "blackboard {c} disappeared in {sample}"
            );
        }
        if sample == "ℝ𝔼" {
            assert!(std::ptr::eq(book.for_char('ℝ'), book.for_char('𝔼')));
        }
    }
    // Primary font priority stays intact when the chosen font has visible BMP glyphs (悠哉手写体.ttf).
    let youzai = fonts()["悠哉手写体.ttf"].clone();
    let book = FontBook::with_text_fallbacks(youzai.clone(), bmp, |_| {
        panic!("covered primary glyph must not load fallbacks")
    })
    .unwrap();
    for c in bmp.chars() {
        assert!(std::ptr::eq(book.for_char(c), youzai.as_ref()), "{c}");
    }
    // 李国夫手写体.ttf maps all 7 BMP blackboard chars to empty outlines, so all fall back internally.
    let li_guofu = fonts()["李国夫手写体.ttf"].clone();
    let book = FontBook::with_text_fallbacks(li_guofu.clone(), bmp, |_| {
        panic!("empty primary outline must use internal AMS subset without loading large fonts")
    })
    .unwrap();
    for c in bmp.chars() {
        assert!(visible_glyph(book.for_char(c), c), "{c}");
        assert!(!std::ptr::eq(book.for_char(c), li_guofu.as_ref()), "{c}");
    }
}

#[test]
fn request_fallbacks_isolate_legacy_bmp_blackboard_drafts() {
    use crate::fine_edit::{Adjustments, LayoutVersion, document_key, key_for_version};
    let bmp = "ℂℍℕℙℚℝℤ";
    let primary = fonts()["云烟体.ttf"].clone();
    let youzai = fonts()["悠哉手写体.ttf"].clone();
    let mut params = Parameters {
        fine_edit: true,
        ..Parameters::default()
    };
    // New fine_edit document and saved Fine29 draft both avoid external font loads.
    let fresh = FontBook::with_request_fallbacks(primary.clone(), bmp, &params, |_| {
        panic!("new fine_edit document must use embedded AMS subset")
    })
    .unwrap();
    params.fine_edits = Some(Adjustments {
        key: document_key(bmp, &params),
        glyphs: vec![],
    });
    let fine29 = FontBook::with_request_fallbacks(primary.clone(), bmp, &params, |_| {
        panic!("Fine29 draft must use embedded AMS subset")
    })
    .unwrap();
    for c in bmp.chars() {
        assert!(std::ptr::eq(fresh.for_char(c), fine29.for_char(c)), "{c}");
    }
    // Legacy < Fine29 draft preserves external fallback resolution for BMP blackboard chars
    // while keeping supplementary 𝔼 on the internal AMS subset.
    let sample = "ℝ𝔼";
    params.fine_edits = Some(Adjustments {
        key: key_for_version(sample, &params, LayoutVersion::Fine11),
        glyphs: vec![],
    });
    let mut loaded = Vec::new();
    let legacy = FontBook::with_request_fallbacks(primary, sample, &params, |name| {
        loaded.push(name.to_owned());
        Ok(fonts().get(name).cloned())
    })
    .unwrap();
    assert_eq!(loaded, FALLBACK_FONT_NAMES);
    assert!(std::ptr::eq(legacy.for_char('ℝ'), youzai.as_ref()));
    assert!(!std::ptr::eq(legacy.for_char('𝔼'), youzai.as_ref()));
    assert!(visible_glyph(legacy.for_char('𝔼'), '𝔼'));
}

#[test]
fn engineering_tables_load_fallbacks_for_cells_and_nested_structures() {
    let sources = [
        ("⟦ ϑ | ϕ | ϱ ; ── ; ϵ | Ω | ℒ ⟧", "ϑϕϱϵΩℒ"),
        (
            "⟦ ω | Ω ; ── ; (μ)/(ϕ) | √(ϵ) ; ── ; x_(θ) | (∇)⃗ ⟧",
            "ωΩμϕϵθ∇",
        ),
        ("⟦ E | Var ; ── ; 𝔼 | 𝔻 ⟧", "𝔼𝔻"),
    ];
    for (source, symbols) in sources {
        assert!(matches!(text::parse(source).as_slice(), [Node::Table(_)]));
        let primary = fonts()["云烟体.ttf"].clone();
        let book = FontBook::with_text_fallbacks(primary.clone(), source, |name| {
            Ok(fonts().get(name).cloned())
        })
        .unwrap();
        assert!(Arc::ptr_eq(&book.fonts[0], &primary));
        for c in symbols.chars() {
            assert!(
                visible_glyph(book.for_char(c), c),
                "table lost {c}: {source}"
            );
            assert_eq!(
                book.for_char(c).rasterize(c, 40.).1,
                {
                    let plain =
                        FontBook::with_text_fallbacks(primary.clone(), &c.to_string(), |name| {
                            Ok(fonts().get(name).cloned())
                        })
                        .unwrap();
                    plain.for_char(c).rasterize(c, 40.).1
                },
                "table and prose must use the same visible symbol {c}"
            );
        }
    }
    FontBook::with_text_fallbacks(
        fonts()["云烟体.ttf"].clone(),
        "⟦ A | 1 ; ── ; B | 2 ⟧",
        |_| panic!("ASCII table must keep lazy font loading"),
    )
    .unwrap();
}

#[test]
fn engineering_symbols_and_calligraphic_transforms_have_real_ink() {
    let source = "ϑϕϖϱϵϰℒℱℋℰℬℐℛℳΩμ°∮∯∰∬∭ℏ∠⊕⊗⊙ℵℓ≅≃≜∴∵";
    let book = FontBook::with_text_fallbacks(fonts()["云烟体.ttf"].clone(), source, |name| {
        Ok(fonts().get(name).cloned())
    })
    .unwrap();
    for symbol in source.chars() {
        assert!(
            visible_glyph(book.for_char(symbol), symbol),
            "missing engineering glyph {symbol}"
        );
    }
}

#[test]
fn all_calligraphic_capitals_have_internal_ink_in_prose_and_table_cells() {
    for source in [
        CALLIGRAPHIC_CAPITALS.to_owned(),
        format!("⟦ {CALLIGRAPHIC_CAPITALS} ; ── ; ℒ ⟧"),
    ] {
        let book = FontBook::with_text_fallbacks(fonts()["云烟体.ttf"].clone(), &source, |_| {
            panic!("calligraphic fallback must work without system or external font assets")
        })
        .unwrap();
        for symbol in CALLIGRAPHIC_CAPITALS.chars() {
            for size in [24., 40., 70.] {
                let font = book.for_char(symbol);
                assert_ne!(
                    font.lookup_glyph_index(symbol),
                    0,
                    "missing calligraphic {symbol}"
                );
                assert!(
                    font.rasterize(symbol, size)
                        .1
                        .iter()
                        .any(|alpha| *alpha >= 128),
                    "invisible calligraphic {symbol}/{size}"
                );
            }
        }
    }
}

#[test]
fn all_fraktur_letters_have_internal_ink_and_respect_primary_coverage() {
    for source in [
        FRAKTUR_LETTERS.to_owned(),
        format!("A_(𝔭) + (𝔤)/(𝔥) + ⟦ 𝔰𝔲(2) ; ── ; 𝔭 ; {FRAKTUR_LETTERS} ⟧"),
    ] {
        let book = FontBook::with_text_fallbacks(fonts()["云烟体.ttf"].clone(), &source, |_| {
            panic!("fraktur fallback must work without system or external font assets")
        })
        .unwrap();
        for symbol in FRAKTUR_LETTERS.chars() {
            for size in [24., 40., 70.] {
                let font = book.for_char(symbol);
                assert_ne!(
                    font.lookup_glyph_index(symbol),
                    0,
                    "missing fraktur {symbol}"
                );
                assert!(
                    font.rasterize(symbol, size)
                        .1
                        .iter()
                        .any(|alpha| *alpha >= 128),
                    "invisible fraktur {symbol}/{size}"
                );
            }
        }
    }
    let youzai_primary = fonts()["悠哉手写体.ttf"].clone();
    let book = FontBook::with_text_fallbacks(youzai_primary.clone(), "ℭℌℑℜℨ", |_| {
        panic!("native BMP fraktur letters must not load external fallback fonts")
    })
    .unwrap();
    for symbol in "ℭℌℑℜℨ".chars() {
        assert!(visible_glyph(&youzai_primary, symbol));
        assert!(std::ptr::eq(book.for_char(symbol), youzai_primary.as_ref()));
    }
    // 李国夫手写体 maps BMP Fraktur codepoints to empty contours, so it must fall back internally.
    let li_primary = fonts()["李国夫手写体.ttf"].clone();
    let li_book = FontBook::with_text_fallbacks(li_primary.clone(), "ℭℌℑℜℨ", |_| {
        panic!("blank primary BMP fraktur glyphs must fall back to PanacheMathFraktur.ttf")
    })
    .unwrap();
    for symbol in "ℭℌℑℜℨ".chars() {
        assert!(!visible_glyph(&li_primary, symbol));
        assert!(!std::ptr::eq(li_book.for_char(symbol), li_primary.as_ref()));
        assert!(visible_glyph(li_book.for_char(symbol), symbol));
    }
    // ASCII letters must never resolve through PanacheMathFraktur.ttf.
    let ascii_book =
        FontBook::with_text_fallbacks(fonts()["云烟体.ttf"].clone(), "AaZz", |_| {
            panic!("ASCII text must not trigger fraktur fallback loading")
        })
        .unwrap();
    assert_eq!(ascii_book.fonts.len(), 1);
}

#[test]
fn non_unicode_macroman_cmap_records_do_not_hijack_missing_latin1_glyphs() {
    let yunyan = fonts()["云烟体.ttf"].clone();
    let huayang = FontBook::load(
        &std::fs::read(
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../assets/font_assets/华阳手写体.ttf"),
        )
        .unwrap(),
    )
    .unwrap();
    let shenyun = FontBook::load(
        &std::fs::read(
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../assets/font_assets/神韵英子楷书.ttf"),
        )
        .unwrap(),
    )
    .unwrap();
    let wenkai = fonts()["霞鹜文楷.ttf"].clone();

    for (font_name, primary, polluted, wrong_glyph) in [
        (
            "云烟体.ttf",
            &yunyan,
            &['Å', '¬', 'É', 'Ö', 'ä'][..],
            ('Å', '≈'),
        ),
        (
            "华阳手写体.ttf",
            &huayang,
            &['Å', '¬', 'É', 'Ö', 'ä', '½'][..],
            ('½', 'Ω'),
        ),
    ] {
        for &c in polluted {
            assert_eq!(
                primary.lookup_glyph_index(c),
                0,
                "{font_name} must not expose MacRoman entry for {c} (U+{:04X})",
                c as u32
            );
            // ½ parses into Node::Fraction(1, 2) and Å decomposes into A + U+030A in normalization.
            if matches!(c, '½' | 'Å') {
                continue;
            }
            let book = FontBook::with_text_fallbacks(primary.clone(), &c.to_string(), |name| {
                Ok(fonts().get(name).cloned())
            })
            .unwrap();
            let chosen = book.for_char(c);
            assert!(
                visible_glyph(chosen, c),
                "{font_name} fallback lost {c} (U+{:04X})",
                c as u32
            );
            assert_eq!(
                chosen.rasterize(c, 36.),
                wenkai.rasterize(c, 36.),
                "{font_name} should fall back to 霞鹜文楷 for {c}"
            );
        }
        assert_ne!(
            primary.rasterize(wrong_glyph.0, 36.).1,
            primary.rasterize(wrong_glyph.1, 36.).1,
            "{font_name} must not render {} as {}",
            wrong_glyph.0,
            wrong_glyph.1
        );
    }

    // Native Unicode cmap entries remain on the selected primary font.
    for c in ['°', '·', '×', '÷'] {
        assert_ne!(yunyan.lookup_glyph_index(c), 0, "云烟体 lost native {c}");
        assert_ne!(
            huayang.lookup_glyph_index(c),
            0,
            "华阳手写体 lost native {c}"
        );
    }
    for c in ['Å', '¬', '²', '³'] {
        assert_ne!(
            shenyun.lookup_glyph_index(c),
            0,
            "神韵英子楷书 lost native {c}"
        );
    }
    for c in ['\u{0080}', '\u{0087}'] {
        assert_eq!(
            shenyun.lookup_glyph_index(c),
            0,
            "神韵英子楷书 must not expose MacRoman entry for U+{:04X}",
            c as u32
        );
    }

    // Conflict-free legacy subtables keep raw bytes intact so fontdue file_hash stays stable.
    let li_bytes = std::fs::read(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/font_assets/李国夫手写体.ttf"),
    )
    .unwrap();
    let li_face = ttf_parser::Face::parse(&li_bytes, 0).unwrap();
    assert!(!has_conflicting_non_unicode_cmap(&li_face));
    let li_raw = Font::from_bytes(li_bytes.as_slice(), FontSettings::default()).unwrap();
    assert_eq!(
        FontBook::load(&li_bytes).unwrap().file_hash(),
        li_raw.file_hash()
    );

    // Single non-Unicode legacy cmap record is left untouched instead of emptied.
    let mut legacy = vec![0u8; 44];
    legacy[0..4].copy_from_slice(&0x0001_0000u32.to_be_bytes());
    legacy[4..6].copy_from_slice(&1u16.to_be_bytes());
    legacy[12..16].copy_from_slice(b"cmap");
    legacy[20..24].copy_from_slice(&28u32.to_be_bytes());
    legacy[24..28].copy_from_slice(&16u32.to_be_bytes());
    legacy[28..30].copy_from_slice(&0u16.to_be_bytes());
    legacy[30..32].copy_from_slice(&1u16.to_be_bytes());
    legacy[32..34].copy_from_slice(&1u16.to_be_bytes());
    legacy[34..36].copy_from_slice(&0u16.to_be_bytes());
    legacy[36..40].copy_from_slice(&12u32.to_be_bytes());
    assert!(strip_non_unicode_cmap_records(&legacy).is_none());

    // Malformed kept Unicode record whose sub_rel points inside the records array is rejected.
    let mut malformed = vec![0u8; 56];
    malformed[0..4].copy_from_slice(&0x0001_0000u32.to_be_bytes());
    malformed[4..6].copy_from_slice(&1u16.to_be_bytes());
    malformed[12..16].copy_from_slice(b"cmap");
    malformed[20..24].copy_from_slice(&28u32.to_be_bytes());
    malformed[24..28].copy_from_slice(&28u32.to_be_bytes());
    malformed[28..30].copy_from_slice(&0u16.to_be_bytes());
    malformed[30..32].copy_from_slice(&2u16.to_be_bytes());
    // Record 0: Unicode pid=3 eid=1 with sub_rel=12 (< records_end=20).
    malformed[32..34].copy_from_slice(&3u16.to_be_bytes());
    malformed[34..36].copy_from_slice(&1u16.to_be_bytes());
    malformed[36..40].copy_from_slice(&12u32.to_be_bytes());
    // Record 1: MacRoman pid=1 eid=0 with sub_rel=20.
    malformed[40..42].copy_from_slice(&1u16.to_be_bytes());
    malformed[42..44].copy_from_slice(&0u16.to_be_bytes());
    malformed[44..48].copy_from_slice(&20u32.to_be_bytes());
    assert!(strip_non_unicode_cmap_records(&malformed).is_none());
}
