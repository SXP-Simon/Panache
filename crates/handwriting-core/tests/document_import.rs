//! Public import regressions built as real ZIP packages with deliberately small OOXML parts.
//! These fixtures exercise document semantics without depending on an Office installation.
use handwriting_core::{
    Limits, document,
    text::{self, Node},
};
use std::io::{Cursor, Write};

const WORD: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const STRICT_WORD: &str = "http://purl.oclc.org/ooxml/wordprocessingml/main";
const MATH: &str = "http://schemas.openxmlformats.org/officeDocument/2006/math";

fn package(parts: &[(&str, &[u8])]) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (path, data) in parts {
        zip.start_file(*path, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(data).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

fn document_xml(body: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><w:document xmlns:w="{WORD}" xmlns:m="{MATH}" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" xmlns:v="urn:schemas-microsoft-com:vml" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><w:body>{body}<w:sectPr/></w:body></w:document>"#
    )
}

fn docx_with_parts(body: &str, extra: &[(&str, &[u8])]) -> Vec<u8> {
    let xml = document_xml(body);
    let content_types = br#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#;
    let relationships = br#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#;
    let mut parts = vec![
        ("[Content_Types].xml", content_types.as_slice()),
        ("_rels/.rels", relationships.as_slice()),
        ("word/document.xml", xml.as_bytes()),
    ];
    parts.extend_from_slice(extra);
    package(&parts)
}

fn import(body: &str) -> String {
    document::extract(
        "复杂样本.DOCX",
        &docx_with_parts(body, &[]),
        &Limits::default(),
    )
    .unwrap()
}

fn paragraph(value: &str) -> String {
    format!("<w:p><w:r><w:t>{value}</w:t></w:r></w:p>")
}

fn cell(value: &str) -> String {
    format!("<w:tc>{}</w:tc>", paragraph(value))
}

fn table(value: &str) -> String {
    format!("<w:tbl><w:tr>{}</w:tr></w:tbl>", cell(value))
}

fn import_error(bytes: &[u8], limits: &Limits) -> String {
    document::extract("sample.docx", bytes, limits)
        .unwrap_err()
        .code
        .to_owned()
}

#[test]
fn paragraphs_and_multiple_tables_keep_document_order() {
    let body = format!(
        "{}{}{}{}{}",
        paragraph("开头"),
        table("表一"),
        paragraph("中间"),
        table("表二"),
        paragraph("结尾")
    );
    assert_eq!(import(&body), "开头\n表一\n中间\n表二\n结尾");
}

#[test]
fn empty_paragraphs_are_real_paragraph_boundaries() {
    assert_eq!(
        import(&format!(
            "{}<w:p/><w:p></w:p>{}",
            paragraph("首"),
            paragraph("尾")
        )),
        "首\n\n\n尾"
    );
}

#[test]
fn multiple_paragraphs_in_a_cell_do_not_join_words() {
    let body = format!(
        "<w:tbl><w:tr><w:tc>{}{}</w:tc>{}</w:tr></w:tbl>",
        paragraph("第一行"),
        paragraph("第二行"),
        cell("相邻列")
    );
    assert_eq!(import(&body), "第一行\n第二行\t相邻列");
}

#[test]
fn nested_tables_keep_parent_cells_and_surrounding_paragraphs() {
    let nested = format!(
        "<w:tbl><w:tr>{}{}</w:tr></w:tbl>",
        cell("内左"),
        cell("内右")
    );
    let body = format!(
        "<w:tbl><w:tr><w:tc>{}{}{}</w:tc>{}</w:tr></w:tbl>{}",
        paragraph("单元格前"),
        nested,
        paragraph("单元格后"),
        cell("外右"),
        paragraph("表后")
    );
    assert_eq!(import(&body), "单元格前\n内左\t内右\n单元格后\t外右\n表后");
}

#[test]
fn horizontal_and_vertical_merges_preserve_logical_columns() {
    for explicit_end in [false, true] {
        let span = if explicit_end {
            "<w:gridSpan w:val=\"2\"></w:gridSpan>"
        } else {
            "<w:gridSpan w:val=\"2\"/>"
        };
        let restart = if explicit_end {
            "<w:vMerge w:val=\"restart\"></w:vMerge>"
        } else {
            "<w:vMerge w:val=\"restart\"/>"
        };
        let continuation = if explicit_end {
            "<w:vMerge></w:vMerge>"
        } else {
            "<w:vMerge/>"
        };
        let body = format!(
            "<w:tbl><w:tr><w:tc><w:tcPr>{span}{restart}</w:tcPr>{}</w:tc>{}</w:tr><w:tr><w:tc><w:tcPr>{span}{continuation}</w:tcPr><w:p/></w:tc>{}</w:tr></w:tbl>",
            paragraph("合并"),
            cell("上右"),
            cell("下右")
        );
        assert_eq!(
            import(&body),
            "合并\t合并\t上右\n合并\t合并\t下右",
            "explicit_end={explicit_end}"
        );
    }
}

#[test]
fn vertical_merge_state_does_not_leak_between_tables() {
    let body = format!(
        "{}<w:tbl><w:tr><w:tc><w:tcPr><w:vMerge/></w:tcPr><w:p/></w:tc>{}</w:tr></w:tbl>",
        table("前表专属"),
        cell("新表")
    );
    assert_eq!(import(&body), "前表专属\n\t新表");
}

#[test]
fn common_exporter_prefixes_and_strict_namespaces_are_equivalent() {
    for (namespace, prefix) in [
        (WORD, "w"),
        (WORD, "w10"),
        (WORD, "wps"),
        (STRICT_WORD, "s"),
    ] {
        let xml = format!(
            "<q:document xmlns:q=\"{namespace}\" xmlns:{prefix}=\"{namespace}\"><q:body><{prefix}:p><{prefix}:r><{prefix}:t>兼容文本</{prefix}:t></{prefix}:r></{prefix}:p></q:body></q:document>"
        );
        let bytes = package(&[("word/document.xml", xml.as_bytes())]);
        assert_eq!(
            document::extract("export.docx", &bytes, &Limits::default()).unwrap(),
            "兼容文本"
        );
    }
    let xml = format!(
        "<document xmlns=\"{WORD}\"><body><p><r><t>默认命名空间</t></r></p></body></document>"
    );
    assert_eq!(
        document::extract(
            "export.docx",
            &package(&[("word/document.xml", xml.as_bytes())]),
            &Limits::default()
        )
        .unwrap(),
        "默认命名空间"
    );
}

#[test]
fn empty_and_explicit_control_elements_are_equivalent() {
    for controls in [
        "<w:tab/><w:br/><w:cr/>",
        "<w:tab></w:tab><w:br></w:br><w:cr></w:cr>",
    ] {
        assert_eq!(
            import(&format!(
                "<w:p><w:r><w:t>A</w:t>{controls}<w:t>B</w:t></w:r></w:p>"
            )),
            "A\t\n\nB"
        );
    }
}

#[test]
fn xml_space_entities_and_unicode_are_preserved() {
    assert_eq!(
        import(
            r#"<w:p><w:r><w:t xml:space="preserve">  甲 &amp; &lt; &gt; &quot; &apos; &#x1F642; &#178;  </w:t></w:r></w:p>"#
        ),
        "  甲 & < > \" ' 🙂 ²  "
    );
}

#[test]
fn content_controls_bookmarks_and_proofing_markers_preserve_visible_text() {
    assert_eq!(
        import(
            r#"<w:sdt><w:sdtPr><w:alias w:val="元数据"/></w:sdtPr><w:sdtContent><w:p><w:bookmarkStart w:id="1" w:name="anchor"/><w:proofErr w:type="spellStart"/><w:r><w:t>受控正文</w:t></w:r><w:proofErr w:type="spellEnd"/><w:bookmarkEnd w:id="1"/></w:p></w:sdtContent></w:sdt>"#
        ),
        "受控正文"
    );
}

#[test]
fn deleted_and_moved_from_text_is_excluded_from_final_revision() {
    assert_eq!(
        import(
            r#"<w:p><w:r><w:t>甲</w:t></w:r><w:del w:id="1"><w:r><w:delText>删除</w:delText><w:t>删除的兼容文本</w:t></w:r></w:del><w:ins w:id="2"><w:r><w:t>新增</w:t></w:r></w:ins><w:moveFrom w:id="3"><w:r><w:t>移动源</w:t></w:r></w:moveFrom><w:moveTo w:id="4"><w:r><w:t>移动终点</w:t></w:r></w:moveTo><w:r><w:t>乙</w:t></w:r></w:p>"#
        ),
        "甲新增移动终点乙"
    );
}

#[test]
fn hidden_run_on_off_values_are_respected() {
    for property in ["vanish", "webHidden"] {
        for (setting, visible) in [
            ("", false),
            (" w:val=\"true\"", false),
            (" w:val=\"1\"", false),
            (" w:val=\"on\"", false),
            (" w:val=\"false\"", true),
            (" w:val=\"0\"", true),
            (" w:val=\"off\"", true),
        ] {
            let body = format!(
                "<w:p><w:r><w:t>前</w:t></w:r><w:r><w:rPr><w:{property}{setting}/></w:rPr><w:t>隐藏</w:t></w:r><w:r><w:t>后</w:t></w:r></w:p>"
            );
            assert_eq!(
                import(&body),
                if visible { "前隐藏后" } else { "前后" },
                "{property}{setting}"
            );
        }
    }
}

#[test]
fn fields_keep_results_and_hyperlinks_keep_display_text() {
    let body = r#"<w:p><w:r><w:t>日期：</w:t><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve"> DATE \@ "yyyy-MM-dd" </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/><w:t>2026-12-10</w:t><w:fldChar w:fldCharType="end"/></w:r><w:r><w:t> 链接：</w:t></w:r><w:hyperlink r:id="rIdLink"><w:r><w:t>说明页面</w:t></w:r></w:hyperlink><w:fldSimple w:instr=" PAGE "><w:r><w:t>7</w:t></w:r></w:fldSimple></w:p>"#;
    assert_eq!(import(body), "日期：2026-12-10 链接：说明页面7");
}

#[test]
fn ordinary_word_superscript_and_subscript_keep_their_meaning() {
    let result = import(
        r#"<w:p><w:r><w:t>H</w:t></w:r><w:r><w:rPr><w:vertAlign w:val="subscript"/></w:rPr><w:t>2</w:t></w:r><w:r><w:t>O x</w:t></w:r><w:r><w:rPr><w:vertAlign w:val="superscript"/></w:rPr><w:t>2</w:t></w:r></w:p>"#,
    );
    let nodes = text::parse(&result);
    assert!(nodes.iter().any(|node| matches!(node, Node::Scripts { upper, lower } if upper.is_empty() && lower == &text::parse("2"))), "{result:?}: {nodes:?}");
    assert!(nodes.iter().any(|node| matches!(node, Node::Scripts { upper, lower } if upper == &text::parse("2") && lower.is_empty())), "{result:?}: {nodes:?}");
}

#[test]
fn textboxes_do_not_overwrite_the_host_paragraph() {
    let body = format!(
        "<w:p><w:r><w:t>正文前</w:t></w:r><w:r><w:pict><v:shape><v:textbox><w:txbxContent>{}{}</w:txbxContent></v:textbox></v:shape></w:pict></w:r><w:r><w:t>正文后</w:t></w:r></w:p>",
        paragraph("框内一"),
        paragraph("框内二")
    );
    let result = import(&body);
    let mut previous = 0;
    for value in ["正文前", "框内一", "框内二", "正文后"] {
        assert_eq!(result.matches(value).count(), 1, "{result:?}");
        let at = result.find(value).unwrap();
        assert!(at >= previous, "{result:?}");
        previous = at + value.len();
    }
}

#[test]
fn alternate_content_uses_one_supported_branch() {
    assert_eq!(
        import(
            r#"<w:p><mc:AlternateContent><mc:Choice Requires="w"><w:r><w:t>首选</w:t></w:r></mc:Choice><mc:Fallback><w:r><w:t>重复回退</w:t></w:r></mc:Fallback></mc:AlternateContent></w:p>"#
        ),
        "首选"
    );
    assert_eq!(
        import(
            r#"<w:p><mc:AlternateContent xmlns:future="urn:unsupported:future"><mc:Choice Requires="future"><w:r><w:t>不支持</w:t></w:r></mc:Choice><mc:Fallback><w:r><w:t>回退正文</w:t></w:r></mc:Fallback></mc:AlternateContent></w:p>"#
        ),
        "回退正文"
    );
}

#[test]
fn alternate_content_skips_unsupported_choice_before_supported_choice() {
    assert_eq!(
        import(
            r#"<w:p><mc:AlternateContent xmlns:future="urn:unsupported:future"><mc:Choice Requires="future"><w:r><w:t>不支持</w:t></w:r></mc:Choice><mc:Choice Requires="w"><w:r><w:t>可读分支</w:t></w:r></mc:Choice><mc:Fallback><w:r><w:t>重复回退</w:t></w:r></mc:Fallback></mc:AlternateContent></w:p>"#
        ),
        "可读分支"
    );
}

#[test]
fn custom_xml_wrapper_keeps_document_content() {
    assert_eq!(
        import(
            r#"<w:customXml w:uri="urn:example" w:element="record"><w:customXmlPr><w:attr w:name="key" w:val="metadata"/></w:customXmlPr><w:p><w:r><w:t>包裹正文</w:t></w:r></w:p></w:customXml>"#
        ),
        "包裹正文"
    );
}

#[test]
fn drawing_metadata_and_foreign_text_do_not_become_body_text() {
    let body = r#"<w:p><w:r><w:t>图前</w:t><w:drawing><wp:inline><wp:docPr id="1" name="Picture 1" descr="图片替代描述"/><a:graphic><a:graphicData><a:t>图表缓存</a:t></a:graphicData></a:graphic></wp:inline></w:drawing><w:t>图后</w:t></w:r></w:p>"#;
    let bytes = docx_with_parts(
        body,
        &[("word/media/image1.png", b"not-decoded-by-text-import")],
    );
    assert_eq!(
        document::extract("image.docx", &bytes, &Limits::default()).unwrap(),
        "图前图后"
    );
}

fn numbered_paragraph(level: u8, value: &str) -> String {
    format!(
        "<w:p><w:pPr><w:numPr><w:ilvl w:val=\"{level}\"/><w:numId w:val=\"7\"/></w:numPr></w:pPr><w:r><w:t>{value}</w:t></w:r></w:p>"
    )
}

fn numbering_xml() -> String {
    format!(
        r#"<w:numbering xmlns:w="{WORD}"><w:abstractNum w:abstractNumId="3"><w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="decimal"/><w:lvlText w:val="%1."/><w:suff w:val="space"/></w:lvl><w:lvl w:ilvl="1"><w:start w:val="1"/><w:numFmt w:val="lowerLetter"/><w:lvlText w:val="%1.%2)"/><w:suff w:val="space"/></w:lvl></w:abstractNum><w:num w:numId="7"><w:abstractNumId w:val="3"/></w:num></w:numbering>"#
    )
}

#[test]
fn multilevel_numbering_increments_and_resets_children() {
    let numbering = numbering_xml();
    let body = [
        (0, "总一"),
        (1, "子一"),
        (1, "子二"),
        (0, "总二"),
        (1, "子重启"),
    ]
    .into_iter()
    .map(|(level, value)| numbered_paragraph(level, value))
    .collect::<String>();
    let bytes = docx_with_parts(&body, &[("word/numbering.xml", numbering.as_bytes())]);
    let result = document::extract("list.docx", &bytes, &Limits::default()).unwrap();
    let lines = result.lines().map(str::trim).collect::<Vec<_>>();
    for (line, marker, value) in lines
        .iter()
        .zip(["1.", "1.a)", "1.b)", "2.", "2.a)"])
        .zip(["总一", "子一", "子二", "总二", "子重启"])
        .map(|((line, marker), value)| (line, marker, value))
    {
        assert!(
            line.starts_with(marker) && line.ends_with(value),
            "{result:?}"
        );
    }
    assert_eq!(lines.len(), 5);
}

#[test]
fn paragraph_style_supplies_numbering() {
    let numbering = numbering_xml();
    let styles = format!(
        r#"<w:styles xmlns:w="{WORD}"><w:style w:type="paragraph" w:styleId="ListBase"><w:pPr><w:numPr><w:ilvl w:val="0"/><w:numId w:val="7"/></w:numPr></w:pPr></w:style><w:style w:type="paragraph" w:styleId="ListDerived"><w:basedOn w:val="ListBase"/></w:style></w:styles>"#
    );
    let body = r#"<w:p><w:pPr><w:pStyle w:val="ListDerived"/></w:pPr><w:r><w:t>样式列表</w:t></w:r></w:p>"#;
    let bytes = docx_with_parts(
        body,
        &[
            ("word/numbering.xml", numbering.as_bytes()),
            ("word/styles.xml", styles.as_bytes()),
        ],
    );
    let result = document::extract("style.docx", &bytes, &Limits::default()).unwrap();
    assert!(result.trim_start().starts_with("1."), "{result:?}");
    assert!(result.ends_with("样式列表"), "{result:?}");
}

#[test]
fn missing_numbering_keeps_item_text() {
    assert_eq!(import(&numbered_paragraph(0, "不能丢失")), "不能丢失");
}

#[test]
fn heading_numbering_uses_style_bindings_and_preserves_explicit_levels() {
    let numbering = format!(
        r#"<w:numbering xmlns:w="{WORD}"><w:abstractNum w:abstractNumId="0">
        <w:lvl w:ilvl="0"><w:pStyle w:val="Heading1"/><w:numFmt w:val="decimal"/><w:lvlText w:val="%1"/><w:suff w:val="space"/></w:lvl>
        <w:lvl w:ilvl="1"><w:pStyle w:val="Heading2"/><w:numFmt w:val="decimal"/><w:lvlText w:val="%1.%2"/><w:suff w:val="space"/></w:lvl>
        <w:lvl w:ilvl="2"><w:pStyle w:val="CustomThird"/><w:numFmt w:val="decimal"/><w:lvlText w:val="%1.%2.%3"/><w:suff w:val="space"/></w:lvl>
        </w:abstractNum><w:num w:numId="7"><w:abstractNumId w:val="0"/></w:num></w:numbering>"#
    );
    let styles = format!(
        r#"<w:styles xmlns:w="{WORD}">
        <w:style w:type="paragraph" w:styleId="Heading1"><w:pPr><w:numPr><w:numId w:val="7"/></w:numPr></w:pPr></w:style>
        <w:style w:type="paragraph" w:styleId="Heading2"><w:basedOn w:val="Heading1"/><w:pPr><w:numPr><w:ilvl w:val="0"/></w:numPr></w:pPr></w:style>
        <w:style w:type="paragraph" w:styleId="InheritedSecond"><w:basedOn w:val="Heading2"/></w:style>
        <w:style w:type="paragraph" w:styleId="CustomThird"><w:basedOn w:val="Heading2"/></w:style>
        </w:styles>"#
    );
    let styled = |style: &str, extra: &str, text: &str| {
        format!(
            r#"<w:p><w:pPr><w:pStyle w:val="{style}"/>{extra}</w:pPr><w:r><w:t>{text}</w:t></w:r></w:p>"#
        )
    };
    let body = [
        styled("Heading1", "", "章"),
        styled("Heading2", "", "节"),
        styled("InheritedSecond", "", "继承节"),
        styled("CustomThird", "", "自定义小节"),
        styled(
            "CustomThird",
            r#"<w:numPr><w:ilvl w:val="0"/></w:numPr>"#,
            "显式章",
        ),
        styled(
            "Heading2",
            r#"<w:numPr><w:numId w:val="0"/></w:numPr>"#,
            "取消编号",
        ),
        numbered_paragraph(1, "显式列表"),
    ]
    .join("");
    let bytes = docx_with_parts(
        &body,
        &[
            ("word/numbering.xml", numbering.as_bytes()),
            ("word/styles.xml", styles.as_bytes()),
        ],
    );
    let result =
        document::extract_with_warnings("headings.docx", &bytes, &Limits::default()).unwrap();
    assert_eq!(
        result.text,
        "1 章\n1.1 节\n1.2 继承节\n1.2.1 自定义小节\n2 显式章\n取消编号\n2.1 显式列表"
    );
    assert!(result.warnings.is_empty());
}

#[test]
fn heading_level_binding_survives_numbering_start_and_level_overrides() {
    let styles = format!(
        r#"<w:styles xmlns:w="{WORD}"><w:style w:type="paragraph" w:styleId="Subheading"><w:pPr><w:numPr><w:numId w:val="7"/></w:numPr></w:pPr></w:style></w:styles>"#
    );
    for override_xml in [
        r#"<w:startOverride w:val="4"/>"#,
        r#"<w:lvl w:ilvl="1"><w:start w:val="4"/><w:numFmt w:val="decimal"/><w:lvlText w:val="%2"/><w:suff w:val="space"/></w:lvl>"#,
    ] {
        let numbering = format!(
            r#"<w:numbering xmlns:w="{WORD}"><w:abstractNum w:abstractNumId="0"><w:lvl w:ilvl="1"><w:pStyle w:val="Subheading"/><w:numFmt w:val="decimal"/><w:lvlText w:val="%2"/><w:suff w:val="space"/></w:lvl></w:abstractNum><w:num w:numId="7"><w:abstractNumId w:val="0"/><w:lvlOverride w:ilvl="1">{override_xml}</w:lvlOverride></w:num></w:numbering>"#
        );
        let body =
            r#"<w:p><w:pPr><w:pStyle w:val="Subheading"/></w:pPr><w:r><w:t>小节</w:t></w:r></w:p>"#;
        let bytes = docx_with_parts(
            body,
            &[
                ("word/styles.xml", styles.as_bytes()),
                ("word/numbering.xml", numbering.as_bytes()),
            ],
        );
        assert_eq!(
            document::extract("override.docx", &bytes, &Limits::default()).unwrap(),
            "4 小节"
        );
    }
}

#[test]
fn known_unicode_symbols_are_kept_and_unmappable_symbols_warn_once() {
    let body = r#"<w:p><w:r><w:t>前</w:t><w:sym w:font="Arial" w:char="0041"/><w:sym w:font="Cambria Math" w:char="03B1"/><w:t>后</w:t></w:r></w:p>"#;
    let result = document::extract_with_warnings(
        "symbols.docx",
        &docx_with_parts(body, &[]),
        &Limits::default(),
    )
    .unwrap();
    assert_eq!(result.text, "前Aα后");
    assert!(result.warnings.is_empty());
    for (font, value) in [
        ("Wingdings", "F0FC"),
        ("Symbol", "0061"),
        ("Arial", "F0FC"),
        ("Arial", "D800"),
        ("Arial", "FFFF"),
        ("Arial", "000A"),
        ("Arial", "not-hex"),
        ("Unknown Face", "0041"),
    ] {
        let body = format!(
            r#"<w:p><w:r><w:t>前</w:t><w:sym w:font="{font}" w:char="{value}"/><w:sym w:font="{font}" w:char="{value}"/><w:t>后</w:t></w:r></w:p>"#
        );
        let result = document::extract_with_warnings(
            "symbols.docx",
            &docx_with_parts(&body, &[]),
            &Limits::default(),
        )
        .unwrap();
        assert_eq!(result.text, "前后");
        assert_eq!(
            result.warnings,
            ["unsupported_word_content"],
            "{font}/{value}"
        );
    }
}

#[test]
fn unsupported_chunk_warns_for_body_cells_and_referenced_notes() {
    let footnotes = format!(
        r#"<w:footnotes xmlns:w="{WORD}"><w:footnote w:id="1"><w:altChunk r:id="chunk" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"/></w:footnote></w:footnotes>"#
    );
    for body in [
        r#"<w:p><w:r><w:t>前</w:t></w:r></w:p><w:altChunk r:id="chunk"/><w:p><w:r><w:t>后</w:t></w:r></w:p>"#,
        r#"<w:tbl><w:tr><w:tc><w:altChunk r:id="chunk"/><w:p><w:r><w:t>单元格</w:t></w:r></w:p></w:tc></w:tr></w:tbl>"#,
        r#"<w:p><w:r><w:t>注释</w:t><w:footnoteReference w:id="1"/></w:r></w:p>"#,
    ] {
        let bytes = docx_with_parts(body, &[("word/footnotes.xml", footnotes.as_bytes())]);
        let result =
            document::extract_with_warnings("chunks.docx", &bytes, &Limits::default()).unwrap();
        assert_eq!(result.warnings, ["unsupported_word_content"]);
        assert!(!result.text.contains("unsupported_word_content"));
    }
}

#[test]
fn ignored_or_unselected_unsupported_content_does_not_warn() {
    let body = r#"<w:p><w:del><w:r><w:sym w:font="Wingdings" w:char="F0FC"/></w:r></w:del><w:r><w:rPr><w:vanish/></w:rPr><w:sym w:font="Wingdings" w:char="F0FC"/></w:r><mc:AlternateContent><mc:Choice Requires="w"><w:r><w:t>可见</w:t></w:r></mc:Choice><mc:Fallback><w:r><w:sym w:font="Wingdings" w:char="F0FC"/></w:r></mc:Fallback></mc:AlternateContent></w:p>"#;
    let footnotes = format!(
        r#"<w:footnotes xmlns:w="{WORD}"><w:footnote w:id="1"><w:altChunk/></w:footnote></w:footnotes>"#
    );
    let bytes = docx_with_parts(body, &[("word/footnotes.xml", footnotes.as_bytes())]);
    let result =
        document::extract_with_warnings("hidden.docx", &bytes, &Limits::default()).unwrap();
    assert_eq!(result.text, "可见");
    assert!(result.warnings.is_empty());
}

#[test]
fn symbol_font_bullets_become_portable_visible_bullets() {
    // Word's built-in List Bullet uses a Symbol-font private-use character.
    // The imported text has no per-run font, so that glyph must be normalized.
    let numbering = format!(
        r#"<w:numbering xmlns:w="{WORD}"><w:abstractNum w:abstractNumId="3"><w:lvl w:ilvl="0"><w:numFmt w:val="bullet"/><w:lvlText w:val="&#xF0B7;"/><w:rPr><w:rFonts w:ascii="Symbol" w:hAnsi="Symbol"/></w:rPr></w:lvl></w:abstractNum><w:num w:numId="7"><w:abstractNumId w:val="3"/></w:num></w:numbering>"#
    );
    let bytes = docx_with_parts(
        &numbered_paragraph(0, "项目"),
        &[("word/numbering.xml", numbering.as_bytes())],
    );
    let result = document::extract("bullet.docx", &bytes, &Limits::default()).unwrap();
    assert!(
        result.trim_start().starts_with('•') && result.ends_with("项目"),
        "{result:?}"
    );
    assert!(!result.contains('\u{f0b7}'));
}

#[test]
fn only_referenced_notes_are_imported_and_separator_notes_are_excluded() {
    let footnotes = format!(
        r#"<w:footnotes xmlns:w="{WORD}"><w:footnote w:type="separator" w:id="-1">{}</w:footnote><w:footnote w:id="4">{}</w:footnote><w:footnote w:id="9">{}</w:footnote></w:footnotes>"#,
        paragraph("脚注分隔符"),
        paragraph("引用脚注"),
        paragraph("未引用脚注")
    );
    let endnotes = format!(
        r#"<w:endnotes xmlns:w="{WORD}"><w:endnote w:id="4">{}</w:endnote></w:endnotes>"#,
        paragraph("引用尾注")
    );
    let body = r#"<w:p><w:r><w:t>正文</w:t><w:footnoteReference w:id="4"/><w:t>中间</w:t><w:endnoteReference w:id="4"/><w:footnoteReference w:id="4"/><w:t>结束</w:t></w:r></w:p>"#;
    let bytes = docx_with_parts(
        body,
        &[
            ("word/footnotes.xml", footnotes.as_bytes()),
            ("word/endnotes.xml", endnotes.as_bytes()),
        ],
    );
    let result = document::extract("notes.docx", &bytes, &Limits::default()).unwrap();
    assert!(
        result.contains("正文") && result.contains("结束"),
        "{result:?}"
    );
    assert_eq!(result.matches("引用脚注").count(), 1, "{result:?}");
    assert_eq!(result.matches("引用尾注").count(), 1, "{result:?}");
    assert!(
        !result.contains("脚注分隔符") && !result.contains("未引用"),
        "{result:?}"
    );
    assert!(
        result.find("引用脚注").unwrap() > result.find("结束").unwrap(),
        "{result:?}"
    );
}

#[test]
fn missing_note_parts_do_not_remove_surrounding_text() {
    let result = import(
        r#"<w:p><w:r><w:t>前</w:t><w:footnoteReference w:id="8"/><w:t>后</w:t></w:r></w:p>"#,
    );
    assert!(
        result.starts_with('前') && result.ends_with('后'),
        "{result:?}"
    );
}

#[test]
fn omml_fraction_radical_and_scripts_survive_as_math_nodes() {
    let body = r#"<w:p><m:oMath><m:f><m:num><m:r><m:t>a+b</m:t></m:r></m:num><m:den><m:r><m:t>c</m:t></m:r></m:den></m:f><m:r><m:t> </m:t></m:r><m:rad><m:deg><m:r><m:t>3</m:t></m:r></m:deg><m:e><m:r><m:t>x</m:t></m:r></m:e></m:rad><m:r><m:t> </m:t></m:r><m:sSubSup><m:e><m:r><m:t>y</m:t></m:r></m:e><m:sub><m:r><m:t>i</m:t></m:r></m:sub><m:sup><m:r><m:t>2</m:t></m:r></m:sup></m:sSubSup></m:oMath></w:p>"#;
    let result = import(body);
    let nodes = text::parse(&result);
    assert!(nodes.iter().any(|node| matches!(node, Node::Fraction(a, b) if a == &text::parse("a+b") && b == &text::parse("c"))), "{result:?}: {nodes:?}");
    assert!(nodes.iter().any(|node| matches!(node, Node::Radical(body, degree) if body == &text::parse("x") && degree == &text::parse("3"))), "{result:?}: {nodes:?}");
    assert!(nodes.iter().any(|node| matches!(node, Node::Scripts { upper, lower } if upper == &text::parse("2") && lower == &text::parse("i"))), "{result:?}: {nodes:?}");
}

#[test]
fn display_math_keeps_surrounding_paragraph_order() {
    let body = format!(
        "{}<m:oMathPara><m:oMath><m:r><m:t>x+y=3</m:t></m:r></m:oMath></m:oMathPara>{}",
        paragraph("公式前"),
        paragraph("公式后")
    );
    assert_eq!(import(&body), "公式前\nx+y=3\n公式后");
}

#[test]
fn omml_matrix_preserves_rows_and_columns_as_a_renderable_table() {
    let result = import(
        r#"<w:p><m:oMath><m:m><m:mr><m:e><m:r><m:t>a</m:t></m:r></m:e><m:e><m:r><m:t>b</m:t></m:r></m:e></m:mr><m:mr><m:e><m:r><m:t>c</m:t></m:r></m:e><m:e><m:r><m:t>d</m:t></m:r></m:e></m:mr></m:m></m:oMath></w:p>"#,
    );
    let nodes = text::parse(&result);
    let expected = vec![
        vec![text::parse("a"), text::parse("b")],
        vec![text::parse("c"), text::parse("d")],
    ];
    assert!(
        nodes
            .iter()
            .any(|node| matches!(node, Node::Table(table) if table.rows == expected)),
        "{result:?}: {nodes:?}"
    );
}

#[test]
fn nested_omml_fraction_does_not_flatten_its_numerator() {
    let result = import(
        r#"<w:p><m:oMath><m:f><m:num><m:f><m:num><m:r><m:t>a</m:t></m:r></m:num><m:den><m:r><m:t>b</m:t></m:r></m:den></m:f></m:num><m:den><m:r><m:t>c</m:t></m:r></m:den></m:f></m:oMath></w:p>"#,
    );
    let nodes = text::parse(&result);
    assert!(nodes.iter().any(|node| matches!(node, Node::Fraction(numerator, denominator) if matches!(numerator.as_slice(), [Node::Fraction(a, b)] if a == &text::parse("a") && b == &text::parse("b")) && denominator == &text::parse("c"))), "{result:?}: {nodes:?}");
}

#[test]
fn omml_hidden_radical_degree_accepts_all_true_values() {
    for value in ["1", "true", "on"] {
        let result = import(&format!(
            r#"<w:p><m:oMath><m:rad><m:radPr><m:degHide m:val="{value}"/></m:radPr><m:deg><m:r><m:t>3</m:t></m:r></m:deg><m:e><m:r><m:t>x</m:t></m:r></m:e></m:rad></m:oMath></w:p>"#
        ));
        let nodes = text::parse(&result);
        assert!(nodes.iter().any(|node| matches!(node, Node::Radical(body, degree) if body == &text::parse("x") && degree.is_empty())), "{value}: {result:?}: {nodes:?}");
    }
}

#[test]
fn omml_accent_and_bar_apply_to_the_complete_expression() {
    for (tag, properties, mark) in [
        (
            "acc",
            "<m:accPr><m:chr m:val=\"&#x302;\"/></m:accPr>",
            '\u{0302}',
        ),
        (
            "bar",
            "<m:barPr><m:pos m:val=\"top\"/></m:barPr>",
            '\u{0305}',
        ),
    ] {
        let result = import(&format!(
            "<w:p><m:oMath><m:{tag}>{properties}<m:e><m:r><m:t>a+b</m:t></m:r></m:e></m:{tag}></m:oMath></w:p>"
        ));
        let nodes = text::parse(&result);
        assert!(nodes.iter().any(|node| matches!(node, Node::Accent(body, actual) if body == &text::parse("a+b") && *actual == mark)), "{result:?}: {nodes:?}");
    }
}

#[test]
fn strict_omml_text_is_retained() {
    let xml = format!(
        r#"<w:document xmlns:w="{STRICT_WORD}" xmlns:m="http://purl.oclc.org/ooxml/officeDocument/math"><w:body><w:p><m:oMath><m:r><m:t>α+β</m:t></m:r></m:oMath></w:p></w:body></w:document>"#
    );
    assert_eq!(
        document::extract(
            "strict.docx",
            &package(&[("word/document.xml", xml.as_bytes())]),
            &Limits::default()
        )
        .unwrap(),
        "α+β"
    );
}

#[test]
fn unrelated_package_parts_are_not_imported() {
    let header = format!(
        "<w:hdr xmlns:w=\"{WORD}\">{}</w:hdr>",
        paragraph("页眉不是正文")
    );
    let bytes = docx_with_parts(
        &paragraph("正文"),
        &[
            ("word/header1.xml", header.as_bytes()),
            ("docProps/core.xml", b"<title>Metadata</title>"),
            ("customXml/item1.xml", b"<data>private cache</data>"),
        ],
    );
    assert_eq!(
        document::extract("parts.docx", &bytes, &Limits::default()).unwrap(),
        "正文"
    );
}

#[test]
fn corrupt_zip_and_missing_main_part_are_rejected() {
    for bytes in [b"not a zip".to_vec(), package(&[("other.xml", b"<root/>")])] {
        assert_eq!(import_error(&bytes, &Limits::default()), "invalid_document");
    }
    let mut truncated = docx_with_parts(&paragraph("正文"), &[]);
    truncated.truncate(truncated.len() / 2);
    assert_eq!(
        import_error(&truncated, &Limits::default()),
        "invalid_document"
    );
}

#[test]
fn malformed_xml_and_doctype_are_rejected() {
    for xml in [
        "<w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"><w:body><w:p><w:r><w:t>truncated",
        "<w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"><w:p></w:body></w:document>",
        "<!DOCTYPE w:document [<!ENTITY x 'expanded'>]><w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"><w:p><w:t>&x;</w:t></w:p></w:document>",
    ] {
        assert_eq!(
            import_error(
                &package(&[("word/document.xml", xml.as_bytes())]),
                &Limits::default()
            ),
            "invalid_document",
            "{xml}"
        );
    }
}

#[test]
fn unknown_entities_are_rejected_without_external_resolution() {
    let bytes = docx_with_parts(&paragraph("&unknown;"), &[]);
    assert_eq!(import_error(&bytes, &Limits::default()), "invalid_document");
}

#[test]
fn upload_and_total_uncompressed_package_limits_are_enforced() {
    let bytes = docx_with_parts(&paragraph("正文"), &[("word/media/image.bin", &[0; 4096])]);
    assert_eq!(
        import_error(
            &bytes,
            &Limits {
                max_file_bytes: bytes.len() - 1,
                ..Limits::default()
            }
        ),
        "upload_limit"
    );
    assert_eq!(
        import_error(
            &bytes,
            &Limits {
                max_archive_bytes: 4095,
                ..Limits::default()
            }
        ),
        "archive_limit"
    );
}

#[test]
fn unicode_text_limit_counts_characters_not_utf8_bytes() {
    let bytes = docx_with_parts(&paragraph("甲🙂乙"), &[]);
    assert_eq!(
        document::extract(
            "unicode.docx",
            &bytes,
            &Limits {
                max_text_chars: 3,
                ..Limits::default()
            }
        )
        .unwrap(),
        "甲🙂乙"
    );
    assert_eq!(
        import_error(
            &bytes,
            &Limits {
                max_text_chars: 2,
                ..Limits::default()
            }
        ),
        "text_limit"
    );
}

#[test]
fn formula_expansion_obeys_text_budget_for_blocks_inline_and_notes() {
    let formula = "<m:oMath><m:m><m:mr><m:e><m:limLow><m:e><m:r><m:t>甲</m:t></m:r></m:e><m:lim><m:r><m:t>n</m:t></m:r></m:lim></m:limLow></m:e></m:mr></m:m></m:oMath>";
    let expected = import(formula);
    for body in [formula.to_owned(), format!("<w:p>{formula}</w:p>")] {
        let bytes = docx_with_parts(&body, &[]);
        assert_eq!(
            document::extract(
                "formula.docx",
                &bytes,
                &Limits {
                    max_text_chars: expected.chars().count(),
                    ..Limits::default()
                }
            )
            .unwrap(),
            expected
        );
        assert_eq!(
            import_error(
                &bytes,
                &Limits {
                    max_text_chars: 8,
                    ..Limits::default()
                }
            ),
            "text_limit"
        );
    }
    let footnotes = format!(
        r#"<w:footnotes xmlns:w="{WORD}" xmlns:m="{MATH}"><w:footnote w:id="1"><w:p>{formula}</w:p></w:footnote></w:footnotes>"#
    );
    for body in [
        format!("<w:p>{formula}{formula}</w:p>"),
        format!(r#"<w:p>{formula}<w:r><w:footnoteReference w:id="1"/></w:r></w:p>"#),
    ] {
        let bytes = docx_with_parts(&body, &[("word/footnotes.xml", footnotes.as_bytes())]);
        assert_eq!(
            import_error(
                &bytes,
                &Limits {
                    max_text_chars: expected.chars().count() + 8,
                    ..Limits::default()
                }
            ),
            "text_limit"
        );
    }
}

#[test]
fn separate_unicode_formulas_share_the_character_budget() {
    let formula = "<m:oMath><m:r><m:t>🙂甲</m:t></m:r></m:oMath>";
    let bytes = docx_with_parts(&format!("<w:p>{formula}{formula}</w:p>"), &[]);
    assert_eq!(
        document::extract(
            "formula.docx",
            &bytes,
            &Limits {
                max_text_chars: 4,
                ..Limits::default()
            }
        )
        .unwrap(),
        "🙂甲🙂甲"
    );
    assert_eq!(
        import_error(
            &bytes,
            &Limits {
                max_text_chars: 3,
                ..Limits::default()
            }
        ),
        "text_limit"
    );
}

#[test]
fn exact_four_byte_unicode_limit_and_empty_document_are_allowed() {
    for (body, expected, max_text_chars) in [
        (paragraph("🙂"), "🙂", 1),
        ("<w:p/>".to_owned(), "", 0),
        (table("🙂"), "🙂", 1),
        (table(""), "", 0),
    ] {
        let bytes = docx_with_parts(&body, &[]);
        assert_eq!(
            document::extract(
                "boundary.docx",
                &bytes,
                &Limits {
                    max_text_chars,
                    ..Limits::default()
                }
            )
            .unwrap(),
            expected
        );
    }
}

#[test]
fn table_expansion_is_subject_to_text_limit() {
    let body = "<w:tbl><w:tr><w:tc><w:tcPr><w:gridSpan w:val=\"1024\"/></w:tcPr><w:p><w:r><w:t>重复</w:t></w:r></w:p></w:tc></w:tr></w:tbl>";
    let bytes = docx_with_parts(body, &[]);
    assert_eq!(
        import_error(
            &bytes,
            &Limits {
                max_text_chars: 100,
                ..Limits::default()
            }
        ),
        "text_limit"
    );
}

#[test]
fn appended_note_text_is_subject_to_text_limit() {
    let footnotes = format!(
        r#"<w:footnotes xmlns:w="{WORD}"><w:footnote w:id="1">{}</w:footnote></w:footnotes>"#,
        paragraph(&"注".repeat(100))
    );
    let bytes = docx_with_parts(
        r#"<w:p><w:r><w:t>正文</w:t><w:footnoteReference w:id="1"/></w:r></w:p>"#,
        &[("word/footnotes.xml", footnotes.as_bytes())],
    );
    assert_eq!(
        import_error(
            &bytes,
            &Limits {
                max_text_chars: 20,
                ..Limits::default()
            }
        ),
        "text_limit"
    );
}

#[test]
fn deeply_nested_xml_and_excessive_zip_entries_are_rejected() {
    let body = format!(
        "{}{}{}",
        "<w:sdt>".repeat(257),
        paragraph("深层"),
        "</w:sdt>".repeat(257)
    );
    assert_eq!(
        import_error(&docx_with_parts(&body, &[]), &Limits::default()),
        "archive_limit"
    );
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..4097 {
        zip.start_file(
            format!("entry-{index}"),
            zip::write::SimpleFileOptions::default(),
        )
        .unwrap();
    }
    let bytes = zip.finish().unwrap().into_inner();
    assert_eq!(import_error(&bytes, &Limits::default()), "archive_limit");
}
