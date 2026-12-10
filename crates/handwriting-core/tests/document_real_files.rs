use handwriting_core::{Limits, document};

#[test]
fn imported_word_equations_are_recognized_by_the_rendering_parser() {
    let bytes = include_bytes!("fixtures/documents/complex-word.docx");
    let text = document::extract("complex-word.docx", bytes, &Limits::default()).unwrap();
    let equation = text
        .lines()
        .find_map(|line| line.strip_prefix("公式："))
        .unwrap();
    let nodes = handwriting_core::text::parse(equation);
    assert!(
        nodes
            .iter()
            .any(|node| matches!(node, handwriting_core::text::Node::Fraction(_, _))),
        "{nodes:?}"
    );
    assert!(
        nodes
            .iter()
            .any(|node| matches!(node, handwriting_core::text::Node::Radical(_, _))),
        "{nodes:?}"
    );
}

#[test]
fn embedded_chinese_pdf_keeps_columns_forms_and_rotated_text() {
    let bytes = include_bytes!("fixtures/documents/complex-text.pdf");
    let text = document::extract("complex-text.pdf", bytes, &Limits::default()).unwrap();
    let mut position = 0;
    for expected in [
        "跨栏标题",
        "左栏第一行",
        "左栏第二行",
        "左栏第三行",
        "右栏第一行",
        "右栏第二行",
        "右栏第三行",
        "第一页结束",
    ] {
        let offset = text[position..]
            .find(expected)
            .unwrap_or_else(|| panic!("Missing or out-of-order {expected:?}:\n{text}"));
        position += offset + expected.len();
    }
    for expected in [
        "第二页正文",
        "α β Ω",
        "嵌套表单中的中文文字",
        "旋转九十度的文字",
    ] {
        assert!(text.contains(expected), "Missing {expected:?}:\n{text}");
        assert_eq!(
            text.matches(expected).count(),
            1,
            "Duplicated {expected:?}:\n{text}"
        );
    }
}

#[test]
fn native_word_package_keeps_mixed_content_in_reading_order() {
    let bytes = include_bytes!("fixtures/documents/complex-word.docx");
    let text = document::extract("complex-word.docx", bytes, &Limits::default()).unwrap();
    let mut position = 0;
    for expected in [
        "复杂 Word 导入样本",
        "正文开始：中文、English、数字 123 与符号 & < >。",
        "加粗内容",
        "斜体内容",
        "制表前\t制表后\n换行后",
        "1.\t编号甲",
        "2.\t编号乙",
        "项目符号项",
        "表格之前",
        "合并表头",
        "末列表头",
        "纵向合并",
        "单元格第一段",
        "单元格第二段",
        "外层前",
        "嵌套左",
        "嵌套右",
        "外层后",
        "末行中",
        "末行右",
        "表格之后",
        "保留的插入",
        "修订结尾",
        "(a+b)/(c)",
        "√(x)",
        "2026-12-10",
        "链接显示文字",
        "第二节正文",
        "第二张表格",
        "全文结束",
    ] {
        let offset = text[position..].find(expected).unwrap_or_else(|| {
            panic!("Missing or out-of-order {expected:?} after {position}:\n{text}")
        });
        position += offset + expected.len();
    }
    for excluded in [
        "已删除内容",
        "隐藏内容",
        "不属于正文的重复页眉",
        "不属于正文的页脚",
        "DATE",
    ] {
        assert!(!text.contains(excluded), "Unexpected {excluded:?}:\n{text}");
    }
}
