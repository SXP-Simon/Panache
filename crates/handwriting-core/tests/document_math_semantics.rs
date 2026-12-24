//! Mathematical meaning survives the DOCX -> editable text -> layout parser path.
use handwriting_core::{
    Cancellation, FontBook, Limits, Parameters, RenderRequest, document, render,
    text::{self, Node, TableKind, TableRule},
};
use std::{
    io::{Cursor, Write},
    path::PathBuf,
};

fn run(value: &str) -> String {
    format!("<m:r><m:t>{value}</m:t></m:r>")
}

fn argument(name: &str, value: &str) -> String {
    format!("<m:{name}>{value}</m:{name}>")
}

fn import(equation: &str) -> String {
    let xml = format!(
        r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><w:body><w:p><m:oMath>{equation}</m:oMath></w:p></w:body></w:document>"#
    );
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file(
        "word/document.xml",
        zip::write::SimpleFileOptions::default(),
    )
    .unwrap();
    zip.write_all(xml.as_bytes()).unwrap();
    document::extract(
        "stem.docx",
        &zip.finish().unwrap().into_inner(),
        &Limits::default(),
    )
    .unwrap()
}

fn table(kind: TableKind, rows: &[&[&str]]) -> Node {
    Node::Table(text::Table {
        kind,
        rows: rows
            .iter()
            .map(|row| row.iter().map(|cell| text::parse(cell)).collect())
            .collect(),
        vertical: vec![TableRule::None; rows[0].len() + 1],
        horizontal: vec![TableRule::None; rows.len() + 1],
    })
}

fn fraction(kind: &str, numerator: &str, denominator: &str) -> String {
    format!(
        r#"<m:f><m:fPr><m:type m:val="{kind}"/></m:fPr>{}{}</m:f>"#,
        argument("num", &run(numerator)),
        argument("den", &run(denominator))
    )
}

fn delimiter(begin: &str, end: &str, body: &str) -> String {
    format!(
        r#"<m:d><m:dPr><m:begChr m:val="{begin}"/><m:endChr m:val="{end}"/></m:dPr>{}</m:d>"#,
        argument("e", body)
    )
}

fn equation_array(rows: &[&str]) -> String {
    format!(
        "<m:eqArr>{}</m:eqArr>",
        rows.iter()
            .map(|row| argument("e", &run(row)))
            .collect::<String>()
    )
}

#[test]
fn no_bar_is_a_vertical_stack_and_binomial_is_not_division() {
    let stack = fraction("noBar", "n", "k");
    assert_eq!(
        text::parse(&import(&stack)),
        [table(TableKind::Matrix, &[&["n"], &["k"]])]
    );
    assert_eq!(
        text::parse(&import(&delimiter("(", ")", &stack))),
        [table(TableKind::Parentheses, &[&["n"], &["k"]])]
    );
    for kind in ["bar", "lin", "skw"] {
        assert_eq!(
            text::parse(&import(&fraction(kind, "a+b", "c+d"))),
            [Node::Fraction(text::parse("a+b"), text::parse("c+d"))]
        );
    }
}

#[test]
fn hidden_phantoms_and_hidden_math_runs_do_not_change_visible_equations() {
    for value in ["0", "false", "off"] {
        let phantom = format!(
            r#"{}<m:phant><m:phantPr><m:show m:val="{value}"/></m:phantPr>{}</m:phant>{}"#,
            run("x+"),
            argument("e", &run("999")),
            run("y")
        );
        assert_eq!(import(&phantom), "x+ y");
    }
    for property in ["vanish", "webHidden", "specVanish"] {
        let equation = format!(
            r#"{}<m:r><w:rPr><w:{property}/></w:rPr><m:t>999</m:t></m:r>{}"#,
            run("x+"),
            run("y")
        );
        assert_eq!(import(&equation), "x+y");
    }
    for properties in [
        "",
        "<m:phantPr/>",
        "<m:phantPr><m:show/></m:phantPr>",
        "<m:phantPr><m:show m:val=\"1\"/></m:phantPr>",
    ] {
        assert_eq!(
            import(&format!(
                "<m:phant>{properties}{}</m:phant>",
                argument("e", &run("x"))
            )),
            "x"
        );
    }
}

#[test]
fn function_arguments_and_limits_keep_their_full_scope() {
    let function = format!(
        "<m:func>{}{}</m:func>",
        argument("fName", &run("sin")),
        argument("e", &run("x+y"))
    );
    assert_eq!(import(&function), "sin(x+y)");
    for (tag, above, below) in [("limLow", "", "x→0"), ("limUpp", "x→0", "")] {
        let limit = format!(
            "<m:{tag}>{}{}</m:{tag}>",
            argument("e", &run("lim")),
            argument("lim", &run("x→0"))
        );
        assert_eq!(
            text::parse(&import(&limit)),
            [Node::Stack {
                base: text::parse("lim"),
                above: text::parse(above),
                below: text::parse(below)
            }]
        );
    }
    let scripted = format!(
        "<m:sSup>{}{}</m:sSup>",
        argument("e", &run("a+b")),
        argument("sup", &run("2"))
    );
    assert_eq!(import(&scripted), "(a+b)^{2}");
}

#[test]
fn invisible_phantom_width_prevents_adjacent_numbers_from_merging() {
    for (width, expected) in [
        ("", "1 2"),
        ("<m:zeroWid m:val=\"false\"/>", "1 2"),
        ("<m:zeroWid/>", "12"),
        ("<m:zeroWid m:val=\"1\"/>", "12"),
    ] {
        let equation = format!(
            r#"{}<m:phant><m:phantPr><m:show m:val="0"/>{width}</m:phantPr>{}</m:phant>{}"#,
            run("1"),
            argument("e", &run("hidden")),
            run("2")
        );
        assert_eq!(import(&equation), expected);
    }
}

#[test]
fn prescripts_keep_a_compound_base_grouped() {
    let equation = format!(
        "<m:sPre>{}{}{}</m:sPre>",
        argument("sub", &run("i")),
        argument("sup", &run("j")),
        argument("e", &run("a+b"))
    );
    assert_eq!(import(&equation), "_{i}^{j}(a+b)");
    assert_eq!(
        text::parse(&import(&equation)),
        text::parse("_{i}^{j}(a+b)")
    );
}

#[test]
fn derivations_and_cases_keep_equation_rows() {
    let rows = equation_array(&["x+y=3", "x-y=1"]);
    assert_eq!(
        text::parse(&import(&rows)),
        [table(TableKind::Matrix, &[&["x+y=3"], &["x-y=1"]])]
    );
    assert_eq!(
        text::parse(&import(&delimiter("{", "", &rows))),
        [table(TableKind::Cases, &[&["x+y=3", ""], &["x-y=1", ""]])]
    );
    assert_eq!(
        text::parse(&import(&delimiter("", "}", &rows))),
        [table(
            TableKind::RightCases,
            &[&["x+y=3", ""], &["x-y=1", ""]]
        )]
    );
}

#[test]
fn nary_binds_the_complete_summand_and_honors_hidden_limits() {
    let equation = format!(
        r#"<m:nary><m:naryPr><m:chr m:val="∑"/><m:supHide m:val="true"/></m:naryPr>{}{}{}</m:nary>"#,
        argument("sub", &run("i=1")),
        argument("sup", &run("999")),
        argument("e", &run("a+b"))
    );
    assert_eq!(import(&equation), "∑_{i=1}(a+b)");
}

#[test]
fn nested_scripts_and_limit_annotations_are_not_rebound() {
    let subscript = format!(
        "<m:sSub>{}{}</m:sSub>",
        argument("e", &run("x")),
        argument("sub", &run("i"))
    );
    let superscript = format!(
        "<m:sSup>{}{}</m:sSup>",
        argument("e", &subscript),
        argument("sup", &run("2"))
    );
    assert_eq!(
        text::parse(&import(&superscript)),
        text::parse("(x_{i})^{2}")
    );
    let lower = format!(
        "<m:limLow>{}{}</m:limLow>",
        argument("e", &run("A;B")),
        argument("lim", &run("x;y"))
    );
    assert_eq!(
        text::parse(&import(&lower)),
        [Node::Stack {
            base: text::parse("A;B"),
            above: vec![],
            below: text::parse("x;y")
        }]
    );
}

#[test]
fn matrix_cells_preserve_semicolons_double_spaces_and_empty_entries() {
    let matrix = format!(
        "<m:m><m:mr>{}{}{}</m:mr><m:mr>{}{}{}</m:mr></m:m>",
        argument("e", &run("a;b")),
        argument("e", &run("x  y")),
        argument("e", ""),
        argument("e", &run("c")),
        argument("e", &run("d")),
        argument("e", &run("e"))
    );
    for (begin, end, kind) in [
        ("[", "]", TableKind::Brackets),
        ("|", "|", TableKind::Determinant),
        ("‖", "‖", TableKind::Norm),
    ] {
        assert_eq!(
            text::parse(&import(&delimiter(begin, end, &matrix))),
            [table(kind, &[&["a;b", "x  y", ""], &["c", "d", "e"]])]
        );
    }
    assert_eq!(
        text::parse(&import(&delimiter("{", "", &matrix))),
        [
            Node::Char('{'),
            table(TableKind::Matrix, &[&["a;b", "x  y", ""], &["c", "d", "e"]])
        ]
    );
}

#[test]
fn vectors_and_group_characters_apply_to_the_complete_base() {
    for chr in ["&#x20D7;", "→"] {
        let vector = format!(
            r#"<m:acc><m:accPr><m:chr m:val="{chr}"/></m:accPr>{}</m:acc>"#,
            argument("e", &run("AB"))
        );
        assert_eq!(
            text::parse(&import(&vector)),
            [Node::Accent(text::parse("AB"), '\u{20d7}')]
        );
    }
    for (pos, chr, above, below) in [("top", "⏞", "⏞", ""), ("bot", "⏟", "", "⏟")] {
        let group = format!(
            r#"<m:groupChr><m:groupChrPr><m:chr m:val="{chr}"/><m:pos m:val="{pos}"/></m:groupChrPr>{}</m:groupChr>"#,
            argument("e", &run("a+b+c"))
        );
        assert_eq!(
            text::parse(&import(&group)),
            [Node::Stack {
                base: text::parse("a+b+c"),
                above: text::parse(above),
                below: text::parse(below)
            }]
        );
    }
}

#[test]
fn imported_stem_structures_render_visible_ink_inside_the_page() {
    let expressions = [
        delimiter("(", ")", &fraction("noBar", "n", "k")),
        delimiter("{", "", &equation_array(&["x+y=3", "x-y=1"])),
        format!(
            "<m:limLow>{}{}</m:limLow>",
            argument("e", &run("lim")),
            argument("lim", &run("x→0"))
        ),
    ];
    let source = expressions
        .iter()
        .map(|equation| import(equation))
        .collect::<Vec<_>>()
        .join("\n");
    let font_path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/font_assets/霞鹜文楷.ttf");
    let fonts = FontBook::from_fonts(
        FontBook::load(&std::fs::read(font_path).unwrap()).unwrap(),
        vec![],
    );
    let request = RenderRequest {
        text: source,
        fonts,
        background: None,
        extra_backgrounds: Vec::new(),
        limits: Limits::default(),
        params: Parameters {
            width: Some(480),
            height: Some(600),
            font_size: 30.,
            line_spacing: 40.,
            left_margin: 20.,
            right_margin: 20.,
            top_margin: 20.,
            bottom_margin: 20.,
            font_size_sigma: 0.,
            word_spacing_sigma: 0.,
            line_spacing_sigma: 0.,
            perturb_x_sigma: 0.,
            perturb_y_sigma: 0.,
            perturb_theta_sigma: 0.,
            strikethrough_probability: 0.,
            seed: 42,
            ..Parameters::default()
        },
    };
    let mut pages = 0;
    render(&request, &Cancellation::default(), |_, image| {
        let mut ink = 0;
        for (x, y, pixel) in image.enumerate_pixels() {
            if pixel[0] < 128 {
                ink += 1;
                assert!(
                    x >= 20 && y >= 20 && x < 460 && y < 580,
                    "clipped ink at {x},{y}"
                );
            }
        }
        assert!(ink > 100);
        pages += 1;
        Ok(())
    })
    .unwrap();
    assert_eq!(pages, 1);
}
