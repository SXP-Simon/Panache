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

#[test]
fn symmetric_function_calls_keep_both_operands_intact() {
    for (source, num, den) in [
        ("P(AB)/P(B)", "P(AB)", "P(B)"),
        ("f(x)/g(x)", "f(x)", "g(x)"),
        ("tr(A)/tr(B)", "tr(A)", "tr(B)"),
        ("ℙ(A∩B)/ℙ(B)", "ℙ(A∩B)", "ℙ(B)"),
        ("C(n, k)/2ⁿ", "C(n, k)", "2ⁿ"),
        ("sin²(x)/x²", "sin²(x)", "x²"),
        ("f_(X)(x)/g(x)", "f_(X)(x)", "g(x)"),
        ("f(x)²/g(x)²", "f(x)²", "g(x)²"),
    ] {
        assert_eq!(
            text::parse(source),
            [Node::Fraction(text::parse(num), text::parse(den))],
            "{source}"
        );
    }
    let mut mixed = chars("求");
    mixed.push(Node::Fraction(text::parse("P(AB)"), text::parse("P(B)")));
    mixed.extend(chars("的值"));
    assert_eq!(text::parse("求P(AB)/P(B)的值"), mixed);
}

#[test]
fn symmetric_parenthesized_postfixes_keep_group_scope() {
    for (source, num, den) in [
        ("(x+1)²/2", "(x+1)²", "2"),
        ("(a+b)ⁿ/(c+d)ⁿ", "(a+b)ⁿ", "(c+d)ⁿ"),
        ("(x+1)^{2}/2", "(x+1)^{2}", "2"),
        ("(z+w)̄/2", "(z+w)̄", "2"),
        ("1/(z+w)̄", "1", "(z+w)̄"),
        ("(2n)!/n!²", "(2n)!", "n!²"),
        ("(M)/(n+1)!", "M", "(n+1)!"),
    ] {
        assert_eq!(
            text::parse(source),
            [Node::Fraction(text::parse(num), text::parse(den))],
            "{source}"
        );
    }
}

#[test]
fn accents_primes_factorials_and_partial_symbols_bind_to_operands() {
    let inv_xbar = text::parse("1/x̄");
    assert!(
        matches!(inv_xbar.as_slice(), [Node::Fraction(_, _)]),
        "expected fraction root, got {inv_xbar:?}"
    );
    assert_eq!(inv_xbar, [Node::Fraction(chars("1"), text::parse("x̄"))]);
    for (source, num, den) in [
        ("x̄/s", "x̄", "s"),
        ("x̄y/z", "x̄y", "z"),
        ("y′/y", "y′", "y"),
        ("1/f′(x)", "1", "f′(x)"),
        ("f′′(x)/f′(x)", "f′′(x)", "f′(x)"),
        ("f̂(ω)/ĝ(ω)", "f̂(ω)", "ĝ(ω)"),
        ("xⁿ/n!", "xⁿ", "n!"),
        ("1/2!", "1", "2!"),
        ("f⁽ⁿ⁾(a)/n!", "f⁽ⁿ⁾(a)", "n!"),
        ("∂y/∂x", "∂y", "∂x"),
        ("∂²u/∂x²", "∂²u", "∂x²"),
        ("∂f(x,y)/∂x", "∂f(x,y)", "∂x"),
        ("1/℘(z)", "1", "℘(z)"),
        ("1/∞", "1", "∞"),
    ] {
        assert_eq!(
            text::parse(source),
            [Node::Fraction(text::parse(num), text::parse(den))],
            "{source}"
        );
    }
}

#[test]
fn symmetric_guards_leave_coefficients_prose_adjacent_fractions_and_bang_tokens_outside() {
    assert_eq!(
        text::parse("2(x+1)/3"),
        [
            Node::Char('2'),
            Node::Fraction(text::parse("x+1"), chars("3"))
        ]
    );
    assert_eq!(
        text::parse("求(x+1)/2"),
        [
            Node::Char('求'),
            Node::Fraction(text::parse("x+1"), chars("2"))
        ]
    );
    assert_eq!(
        text::parse("(1)/(2)(3)/(4)"),
        [
            Node::Fraction(chars("1"), chars("2")),
            Node::Fraction(chars("3"), chars("4")),
        ]
    );
    assert_eq!(
        text::parse("(a)/(f_(Y))(c)/(d)"),
        [
            Node::Fraction(chars("a"), text::parse("f_(Y)")),
            Node::Fraction(chars("c"), chars("d")),
        ]
    );
    assert_eq!(
        text::parse("yes/no!"),
        [Node::Fraction(chars("yes"), chars("no")), Node::Char('!')]
    );
    assert_eq!(
        text::parse("a/b!=0"),
        [
            Node::Fraction(chars("a"), chars("b")),
            Node::Char('!'),
            Node::Char('='),
            Node::Char('0'),
        ]
    );
    assert_eq!(
        text::parse("n!!/k"),
        [Node::Fraction(chars("n!!"), chars("k"))]
    );
    assert_eq!(
        text::parse("a/b!!=0"),
        [
            Node::Fraction(chars("a"), chars("b")),
            Node::Char('!'),
            Node::Char('!'),
            Node::Char('='),
            Node::Char('0'),
        ]
    );
    assert_eq!(
        text::parse("a/n![0]"),
        [
            Node::Fraction(chars("a"), chars("n")),
            Node::Char('!'),
            Node::Char('['),
            Node::Char('0'),
            Node::Char(']'),
        ]
    );
    assert_eq!(
        text::parse("(a/b)̄/c"),
        [Node::Fraction(
            vec![Node::Accent(
                vec![Node::Fraction(chars("a"), chars("b"))],
                '\u{0304}',
            )],
            chars("c"),
        )]
    );
    assert_eq!(
        text::parse("f(x)!/g(x)"),
        [Node::Fraction(text::parse("f(x)!"), text::parse("g(x)"))]
    );
    assert_eq!(
        text::parse("2²!/k"),
        [Node::Fraction(text::parse("2²!"), chars("k"))]
    );
    assert_eq!(text::parse("yes!/no"), chars("yes!/no"));
    assert_eq!(
        text::parse("(a+b/c"),
        [
            Node::Char('('),
            Node::Char('a'),
            Node::Char('+'),
            Node::Fraction(chars("b"), chars("c")),
        ]
    );
    assert_eq!(
        text::parse("a/f(b"),
        [
            Node::Fraction(chars("a"), chars("f")),
            Node::Char('('),
            Node::Char('b'),
        ]
    );
    // Slash-free runs and runs separated by whitespace or operators from a later fraction stay fast and literal.
    let long_mixed = format!("{} a/b", "中a".repeat(2000));
    let parsed = text::parse(&long_mixed);
    assert_eq!(parsed.len(), 4002);
    assert!(matches!(parsed.last(), Some(Node::Fraction(_, _))));
    let long_cjk_run = format!("{}*a/b", "中a".repeat(2000));
    let parsed_cjk = text::parse(&long_cjk_run);
    assert_eq!(parsed_cjk.len(), 4002);
    assert!(matches!(parsed_cjk.last(), Some(Node::Fraction(_, _))));
    let long_prime_ops = format!("{}+a/b", "x′".repeat(2000));
    let parsed_prime = text::parse(&long_prime_ops);
    assert_eq!(parsed_prime.len(), 4002);
    assert!(matches!(parsed_prime.last(), Some(Node::Fraction(_, _))));
}
