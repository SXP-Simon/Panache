use super::*;
use crate::fine_edit::LayoutVersion;

const SYMBOLS: &str = "{}∪∩⋃⋂∈∉∋∌⊂⊃⊆⊇⊄⊅⊈⊉⊊⊋∖∅";

#[test]
fn set_ink_uses_the_selected_font_or_its_sampled_pen() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/font_assets");
    let load =
        |name| FontBook::load(&std::fs::read(root.join(format!("{name}.ttf"))).unwrap()).unwrap();
    let fallback = load("霞鹜文楷");
    for (name, preserved) in [
        ("李国夫手写体", ""),
        ("青叶手写体", "{}"),
        ("志莽行书", "{}"),
        ("云烟体", "{}∈∩∪"),
        ("华阳手写体", "{}∈∩∪"),
        ("神韵英子楷书", "{}∈∩∪"),
        ("霞鹜漫黑", "{}∅∈∉∋∌∩∪⊂⊃⊄⊅⊆⊇⊊⊋"),
        ("霞鹜文楷", SYMBOLS),
        ("悠哉手写体", SYMBOLS),
    ] {
        let primary = if name == "霞鹜文楷" {
            fallback.clone()
        } else {
            load(name)
        };
        let book = FontBook::from_fonts(primary, vec![fallback.clone()]);
        let mut current = Glyphs::new(&book);
        let mut old = Glyphs::new(&book);
        old.set_layout_version(LayoutVersion::Fine6);
        for size in [18., 37., 72.] {
            for c in SYMBOLS.chars() {
                let glyph = current.glyph(c, size).unwrap();
                let previous = old.glyph(c, size).unwrap();
                assert!(
                    glyph.ink && glyph.mask.iter().any(|&a| a >= 128),
                    "{name} {c} {size}"
                );
                if preserved.contains(c) {
                    assert_eq!(
                        (glyph.mask, glyph.top, glyph.left, glyph.advance),
                        (previous.mask, previous.top, previous.left, previous.advance),
                        "{name} {c} {size} native ink and placement"
                    );
                } else {
                    assert_ne!(
                        glyph.mask, previous.mask,
                        "{name} {c} {size} must replace the old glyph"
                    );
                }
            }
            for c in "AU()[]\\→≤Ω".chars() {
                let glyph = current.glyph(c, size).unwrap();
                let previous = old.glyph(c, size).unwrap();
                assert_eq!(
                    (glyph.mask, glyph.top, glyph.left, glyph.advance),
                    (previous.mask, previous.top, previous.left, previous.advance),
                    "{name} {c} {size} outside the set family"
                );
            }
        }
    }
}

#[test]
fn sampled_set_operators_preserve_openings_and_relation_marks() {
    let mut glyphs = Glyphs::new(&books()[1]); // 李国夫 triggers the sampled pen for every member.
    for size in [18., 37., 72.] {
        // At the center of an open curve, ink belongs entirely to its closed side.
        for (c, vertical, far) in [
            ('∪', true, true),
            ('∩', true, false),
            ('⋃', true, true),
            ('⋂', true, false),
            ('⊂', false, false),
            ('⊃', false, true),
        ] {
            let mask = glyphs.glyph(c, size).unwrap().mask;
            let (w, h) = mask.dimensions();
            let span = if vertical { h } else { w };
            let ink: Vec<_> = (0..span)
                .filter(|&i| {
                    let p = if vertical { (w / 2, i) } else { (i, h / 2) };
                    mask[p][0] >= 96
                })
                .collect();
            assert!(!ink.is_empty(), "{c} {size} has a center stroke");
            assert!(
                ink.iter().all(|&i| if far {
                    i * 2 >= span - 1
                } else {
                    i * 2 <= span
                }),
                "{c} {size} opening direction"
            );
        }
        for (a, b) in [
            ('{', '}'),
            ('∪', '⋃'),
            ('∩', '⋂'),
            ('∈', '∋'),
            ('∈', '∉'),
            ('∋', '∌'),
            ('⊂', '⊆'),
            ('⊃', '⊇'),
            ('⊂', '⊄'),
            ('⊃', '⊅'),
            ('⊆', '⊈'),
            ('⊇', '⊉'),
            ('⊆', '⊊'),
            ('⊇', '⊋'),
            ('⊈', '⊊'),
            ('⊉', '⊋'),
            ('∅', '0'),
            ('∖', '\\'),
        ] {
            assert_ne!(
                glyphs.glyph(a, size).unwrap().mask,
                glyphs.glyph(b, size).unwrap().mask,
                "{a} and {b} at {size} must remain distinguishable"
            );
        }
    }
}
