use handwriting_core::text::{self, Node};

fn chars(source: &str) -> Vec<Node> {
    source.chars().map(Node::Char).collect()
}

fn scripts(upper: &str, lower: &str) -> Node {
    Node::Scripts {
        upper: chars(upper),
        lower: chars(lower),
    }
}

fn quotient(numerator: &str, denominator: &str, script: Option<Node>) -> Node {
    let mut denominator = chars(denominator);
    denominator.extend(script);
    Node::Fraction(chars(numerator), denominator)
}

#[test]
fn imported_acceleration_places_squared_seconds_inside_the_denominator() {
    let mut expected = chars("a = ");
    expected.push(quotient("F", "m", None));
    expected.extend(chars(" = 3 "));
    expected.push(quotient("m", "s", Some(scripts("2", ""))));
    assert_eq!(text::parse("a = (F)/(m) = 3 m/s^{2}"), expected);
}

#[test]
fn explicit_upper_lower_and_combined_scripts_bind_to_the_denominator() {
    for source in ["m/s^{2}", "m/s^(2)", "m/s²"] {
        assert_eq!(
            text::parse(source),
            [quotient("m", "s", Some(scripts("2", "")))],
            "{source}"
        );
    }
    for source in ["m/s_{i}", "m/s_(i)", "m/sᵢ"] {
        assert_eq!(
            text::parse(source),
            [quotient("m", "s", Some(scripts("", "i")))],
            "{source}"
        );
    }
    for source in ["m/s^{2}_{i}", "m/s_{i}^{2}", "m/s^{2}ᵢ", "m/sᵢ^{2}"] {
        assert_eq!(
            text::parse(source),
            [quotient("m", "s", Some(scripts("2", "i")))],
            "{source}"
        );
    }
}

#[test]
fn grouped_quotient_scripts_remain_outside_the_fraction() {
    for source in ["(m/s)^{2}", "((m)/(s))^{2}"] {
        assert_eq!(
            text::parse(source),
            [
                Node::Char('('),
                quotient("m", "s", None),
                Node::Char(')'),
                scripts("2", "")
            ],
            "{source}"
        );
    }
    assert_eq!(
        text::parse("m/(s+t)^{2}"),
        [quotient("m", "(s+t)", Some(scripts("2", "")))]
    );
    assert_eq!(
        text::parse("m/f(x)_{i}"),
        [quotient("m", "f(x)", Some(scripts("", "i")))]
    );
}

#[test]
fn prepared_nested_fractions_keep_operand_and_script_boundaries() {
    let inner = quotient("b", "c", Some(scripts("2", "")));
    assert_eq!(
        text::parse("(a)/((b)/(c^{2}))"),
        [Node::Fraction(chars("a"), vec![inner.clone()])]
    );
    assert_eq!(
        text::parse("((b)/(c^{2}))/(d)"),
        [Node::Fraction(vec![inner], chars("d"))]
    );
    assert_eq!(
        text::parse("(a)/(b^{(c)/(d)})"),
        [Node::Fraction(
            chars("a"),
            vec![
                Node::Char('b'),
                Node::Scripts {
                    upper: vec![quotient("c", "d", None)],
                    lower: vec![]
                }
            ]
        )]
    );
}

#[test]
fn literal_paths_code_and_incomplete_or_spaced_scripts_keep_their_boundaries() {
    for source in [
        "folder_name/s_{i}",
        "folder/s_1.txt",
        "https://example.invalid/m/s^{2}",
        r"C:\notes\s_{i}",
        "`m/s_{i}`",
        "m/s_{i",
    ] {
        assert_eq!(text::parse(source), chars(source), "{source}");
    }
    let mut spaced = vec![quotient("m", "s", None), Node::Char(' ')];
    spaced.push(scripts("2", ""));
    assert_eq!(text::parse("m/s ^{2}"), spaced);
    let mut incomplete = vec![quotient("m", "s", None)];
    incomplete.extend(chars("^{2"));
    assert_eq!(text::parse("m/s^{2"), incomplete);
}
