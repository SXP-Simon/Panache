use super::*;
use tempfile::tempdir;

const HANDLEE: &[u8] = include_bytes!("../../assets/latin/Handlee-Regular.ttf");
const INDIE: &[u8] = include_bytes!("../../assets/latin/IndieFlower-Regular.ttf");

// Two genuinely different faces. TTC table offsets are relative to the entire collection.
fn collection() -> Vec<u8> {
    let mut out = b"ttcf\0\x01\0\0\0\0\0\x02".to_vec();
    out.resize(20, 0);
    for (idx, font) in [HANDLEE, INDIE].into_iter().enumerate() {
        let start = out.len();
        out[12 + 4 * idx..16 + 4 * idx].copy_from_slice(&(start as u32).to_be_bytes());
        out.extend_from_slice(font);
        let tables = u16::from_be_bytes([font[4], font[5]]) as usize;
        for i in 0..tables {
            let field = &mut out[start + 20 + 16 * i..start + 24 + 16 * i];
            let offset = u32::from_be_bytes(field.try_into().unwrap()) + start as u32;
            field.copy_from_slice(&offset.to_be_bytes());
        }
        out.resize(out.len().next_multiple_of(4), 0);
    }
    out
}

#[test]
fn search_pages_sources_and_collection_face_bytes() {
    let home = tempdir().unwrap();
    let user = home.path().join("my-fonts");
    let system = home.path().join("system");
    fs::create_dir_all(&system).unwrap();
    fs::create_dir_all(&user).unwrap();
    fs::write(system.join("sample.ttf"), HANDLEE).unwrap();
    fs::write(user.join("sample.ttf"), INDIE).unwrap();
    fs::write(user.join("collection.ttc"), collection()).unwrap();
    fs::write(user.join("bad.ttf"), b"not a font").unwrap();
    let catalog = LocalFonts {
        user_dir: Some(user.clone()),
        ..LocalFonts::new(vec!["sample.ttf".to_owned()], 110_000)
    };
    let index = catalog.scan(|db| db.load_fonts_dir(&system));
    *catalog.index.lock().unwrap() = Some(index);

    let first = catalog
        .search(&FontSearch {
            limit: Some(2),
            ..Default::default()
        })
        .unwrap();
    assert_eq!((first.total, first.next_offset), (5, Some(2)));
    assert_eq!(first.fonts[0].id, "sample.ttf");
    let last = catalog
        .search(&FontSearch {
            offset: 2,
            ..Default::default()
        })
        .unwrap();
    assert_eq!((last.fonts.len(), last.next_offset), (3, None));
    let query = |q: &str, source| {
        catalog
            .search(&FontSearch {
                query: q.into(),
                source: Some(source),
                ..Default::default()
            })
            .unwrap()
            .fonts
    };
    let twins = query("SAMPLE", FontSource::System);
    assert_eq!(twins.len(), 1);
    let personal = query("sample", FontSource::User);
    assert_ne!(personal[0].id, twins[0].id);
    assert_eq!(catalog.read(&personal[0].id).unwrap().1, INDIE);
    assert!(catalog.read("../sample.ttf").is_err());
    assert!(catalog.read("sample.ttf").is_err());
    let faces = query("COLLECTION", FontSource::User);
    assert_eq!(faces.len(), 2);
    for face in faces {
        assert!(face.filename.ends_with(".ttf"));
        let bytes = catalog.read(&face.id).unwrap().1;
        assert!(!bytes.starts_with(b"ttcf"));
        assert_eq!(display_name(&bytes, 0).as_ref(), Some(&face.name));
        let expected = if face.filename.ends_with("-2.ttf") {
            INDIE
        } else {
            HANDLEE
        };
        assert_eq!(display_name(expected, 0), display_name(&bytes, 0));
    }
    assert!(
        catalog
            .search(&FontSearch {
                limit: Some(101),
                ..Default::default()
            })
            .is_err()
    );
    fs::remove_file(user.join("sample.ttf")).unwrap();
    assert!(catalog.read(&personal[0].id).is_err());
}

#[test]
fn unavailable_personal_directory_keeps_other_sources_usable() {
    let home = tempdir().unwrap();
    let system_font = home.path().join("system.ttf");
    fs::write(&system_font, HANDLEE).unwrap();
    // An existing regular file prevents the personal directory from being created.
    for path in [None, Some(system_font.join("fonts"))] {
        let catalog = LocalFonts {
            user_dir: path,
            ..LocalFonts::new(vec!["bundled.ttf".into()], 50_000)
        };
        let index = catalog.scan(|db| db.load_font_file(&system_font).unwrap());
        *catalog.index.lock().unwrap() = Some(index);
        let results = catalog.search(&FontSearch::default()).unwrap();
        assert_eq!(results.total, 2);
        assert!(results.user_dir.is_none());
        assert_eq!(results.fonts[0].id, "bundled.ttf");
        let system = catalog
            .search(&FontSearch {
                source: Some(FontSource::System),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(catalog.read(&system.fonts[0].id).unwrap().1, HANDLEE);
        let personal = catalog.search(&FontSearch {
            source: Some(FontSource::User),
            ..Default::default()
        });
        let error = personal.err().unwrap();
        assert!(error.message.contains("directory"));
        assert_eq!(
            catalog.read("user:missing").err().unwrap().message,
            error.message
        );
    }
}

#[test]
fn bundled_family_changes_on_rescan_without_changing_the_catalog_id() {
    let dir = tempdir().unwrap();
    let filename = "sample.ttf";
    let path = dir.path().join(filename);
    let catalog = LocalFonts {
        user_dir: None,
        ..LocalFonts::new(vec![filename.to_owned()], 110_000)
            .with_bundled_dir(dir.path().to_owned())
    };
    let scan = || *catalog.index.lock().unwrap() = Some(catalog.scan(|_| {}));
    let search = |query: &str| {
        catalog
            .search(&FontSearch {
                query: query.into(),
                source: Some(FontSource::Bundled),
                ..Default::default()
            })
            .unwrap()
    };
    fs::write(&path, HANDLEE).unwrap();
    scan();
    let page = search("hAnDlEe");
    assert_eq!(page.total, 1);
    let entry = &page.fonts[0];
    assert_eq!(
        (&*entry.id, &*entry.name, &*entry.filename),
        (filename, filename, filename)
    );
    fs::write(&path, INDIE).unwrap();
    assert_eq!(search("handlee").total, 1);
    scan();
    assert_eq!(search("handlee").total, 0);
    assert_eq!(search("indie flower").fonts[0].id, filename);

    fs::write(&path, b"not an OpenType font").unwrap();
    scan();
    assert_eq!(search("indie flower").total, 0);
    assert_eq!(search("SAMPLE").fonts[0].id, filename);
}

const MINI_SVG_FONT: &[u8] = br#"<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg">
  <defs>
    <font id="FallbackFontId" horiz-adv-x="500">
      <font-face font-family="PanacheMiniEMS" units-per-em="1000" ascent="800" descent="-200"/>
      <glyph unicode="A" horiz-adv-x="600" d="M 50 0 L 300 700 L 550 0 M 150 280 L 450 280"/>
      <glyph unicode=" " horiz-adv-x="300"/>
    </font>
  </defs>
</svg>"#;

#[test]
fn single_line_svg_fonts_are_indexed_by_family_and_ignore_plain_svg() {
    let dir = tempdir().unwrap();
    let user = dir.path().join("user");
    let bundled = dir.path().join("bundled");
    let nested = user.join("hershey/ems");
    fs::create_dir_all(&nested).unwrap();
    fs::create_dir_all(&bundled).unwrap();
    fs::write(nested.join("mini-ems.svg"), MINI_SVG_FONT).unwrap();
    fs::write(
        user.join("diagram.svg"),
        b"<svg xmlns=\"http://www.w3.org/2000/svg\"><rect width=\"10\" height=\"10\"/></svg>",
    )
    .unwrap();
    fs::write(bundled.join("bundled-ems.svg"), MINI_SVG_FONT).unwrap();

    let catalog = LocalFonts {
        user_dir: Some(user.clone()),
        ..LocalFonts::new(vec!["bundled-ems.svg".into()], 110_000).with_bundled_dir(bundled)
    };
    *catalog.index.lock().unwrap() = Some(catalog.scan(|_| {}));

    let all = catalog.search(&FontSearch::default()).unwrap();
    assert_eq!(all.total, 2);

    let bundled_hit = catalog
        .search(&FontSearch {
            query: "panacheminiems".into(),
            source: Some(FontSource::Bundled),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(bundled_hit.total, 1);
    assert_eq!(bundled_hit.fonts[0].id, "bundled-ems.svg");

    let user_hit = catalog
        .search(&FontSearch {
            query: "panacheminiems".into(),
            source: Some(FontSource::User),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(user_hit.total, 1);
    assert_eq!(user_hit.fonts[0].name, "PanacheMiniEMS");
    assert_eq!(user_hit.fonts[0].filename, "mini-ems.svg");
    assert!(user_hit.fonts[0].id.starts_with("user:"));

    let (entry, bytes) = catalog.read(&user_hit.fonts[0].id).unwrap();
    assert_eq!(entry.filename, "mini-ems.svg");
    assert_eq!(bytes, MINI_SVG_FONT);

    // Swap with TTF bytes after scan -> read() must reject non-single-line payloads.
    fs::write(nested.join("mini-ems.svg"), HANDLEE).unwrap();
    assert!(catalog.read(&user_hit.fonts[0].id).is_err());

    fs::remove_file(nested.join("mini-ems.svg")).unwrap();
    assert!(catalog.read(&user_hit.fonts[0].id).is_err());

    // font_id fallback when font-family is omitted, plus oversize and symlink rejection.
    let id_only_svg = br#"<svg xmlns="http://www.w3.org/2000/svg"><defs><font id="IdOnlyHershey" horiz-adv-x="500"><font-face units-per-em="1000" ascent="800" descent="-200"/><glyph unicode="A" horiz-adv-x="600" d="M 50 0 L 300 700 L 550 0"/></font></defs></svg>"#;
    let id_only_path = user.join("id-only.svg");
    fs::write(&id_only_path, id_only_svg).unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(&id_only_path, user.join("linked.svg")).unwrap();
    let small_limit = LocalFonts {
        user_dir: Some(user.clone()),
        ..LocalFonts::new(Vec::new(), 120)
    };
    *small_limit.index.lock().unwrap() = Some(small_limit.scan(|_| {}));
    assert_eq!(
        small_limit
            .search(&FontSearch {
                source: Some(FontSource::User),
                ..Default::default()
            })
            .unwrap()
            .total,
        0
    );
    *catalog.index.lock().unwrap() = Some(catalog.scan(|_| {}));
    let id_hits = catalog
        .search(&FontSearch {
            query: "idonlyhershey".into(),
            source: Some(FontSource::User),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(id_hits.total, 1);
    assert_eq!(id_hits.fonts[0].filename, "id-only.svg");
    assert_eq!(id_hits.fonts[0].name, "IdOnlyHershey");
}
