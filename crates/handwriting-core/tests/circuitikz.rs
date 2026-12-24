//! 2026-10-22：共享作业电路语料及有界解析回归，不执行外部 TeX。
use handwriting_core::text::{self, Node, circuit};
fn env(body: &str) -> String {
    format!("{}{}{}", circuit::BEGIN, body, circuit::END)
}
#[test]
fn shared_circuit_fixtures_are_atomic() {
    let cases: serde_json::Value =
        serde_json::from_str(include_str!("fixtures/circuitikz.json")).unwrap();
    for case in cases.as_array().unwrap() {
        let source = case["source"].as_str().unwrap();
        let valid = case["valid"].as_bool().unwrap();
        assert_eq!(circuit::parse(source).is_some(), valid, "{}", case["id"]);
        if valid {
            let expected: &[&str] = match case["id"].as_str().unwrap() {
                "school-parabola" | "flowchart-maximum" | "flowchart-named-nodes" => &[],
                "rc-lowpass" | "named-relative" | "component-shorthand" => &["C", "R", "V"],
                "rlc-ac" => &["C", "L", "R", "sV"],
                "parallel-current" => &["C", "I", "R"],
                "switch-capacitor" => &["C", "R", "battery1", "switch"],
                "voltmeter-ammeter" => &["R", "ammeter", "battery1", "switch", "voltmeter"],
                "dependent-source-amplifier" => &["cI", "cV", "vC", "vR"],
                "diode-bridge" => &["D", "D", "D", "D", "R"],
                "orthogonal-ports" | "unit-labels" => &["C", "R"],
                "reverse-led" => &["R", "led"],
                "node-labels" => &["R"],
                _ => panic!("new fixture requires semantic assertion"),
            };
            let circuit = circuit::parse(source).unwrap();
            if case["id"] == "dependent-source-amplifier" {
                assert!(circuit.american);
                assert!(circuit.extended_nodes && circuit.positioned_nodes);
                assert_eq!(circuit.decorations.len(), 1);
                assert_eq!(circuit.decorations[0].point, circuit::Point(6., 3.));
                assert_eq!(circuit.decorations[0].kind, "above");
            }
            if case["id"] == "flowchart-named-nodes" {
                assert!(circuit.flowchart && circuit.extended_nodes && circuit.positioned_nodes);
                assert_eq!(circuit.decorations.len(), 3);
                assert_eq!(circuit.segments.len(), 2);
                assert!(circuit.segments.iter().all(|edge| edge.end_arrow));
                assert_eq!(circuit.segments[0].start, circuit::Point(0., 0.));
                assert_eq!(circuit.segments[0].end, circuit::Point(0., -2.5));
                assert_eq!(circuit.segments[1].start, circuit::Point(0., -2.5));
                assert_eq!(circuit.segments[1].end, circuit::Point(0., -5.));
            }
            if case["id"] == "flowchart-maximum" {
                assert!(circuit.flowchart);
                assert_eq!(circuit.segments.len(), 6);
                assert!(circuit.segments.iter().all(|edge| edge.end_arrow));
                let ends: Vec<_> = circuit
                    .decorations
                    .iter()
                    .filter(|node| node.kind == "ellipse")
                    .map(|node| (node.point, node.text.as_str()))
                    .collect();
                assert_eq!(
                    ends,
                    [
                        (circuit::Point(0., 0.), "开始"),
                        (circuit::Point(0., -9.5), "结束")
                    ]
                );
            }
            if case["id"] == "school-parabola" {
                assert_eq!(circuit.segments.len(), 2);
                assert!(circuit.segments.iter().all(|s| s.end_arrow));
                assert_eq!(circuit.plots.len(), 1);
                let curve = &circuit.plots[0];
                assert_eq!(curve.len(), 65);
                assert_eq!(curve[0], circuit::Point(-2., 3.));
                assert_eq!(curve[16], circuit::Point(-1., 0.));
                assert_eq!(curve[32], circuit::Point(0., -1.));
                assert_eq!(curve[48], circuit::Point(1., 0.));
                assert_eq!(curve[64], circuit::Point(2., 3.));
            }
            let mut actual: Vec<_> = circuit
                .segments
                .iter()
                .filter(|s| s.kind != "short")
                .map(|s| s.kind.as_str())
                .collect();
            actual.sort_unstable();
            assert_eq!(actual, expected, "{} topology", case["id"]);
        }
        let nodes = text::parse(source);
        assert_eq!(
            matches!(nodes.as_slice(), [Node::Circuit(_)]),
            valid,
            "{}",
            case["id"]
        );
        if !valid {
            let literal: String = nodes
                .iter()
                .map(|n| match n {
                    Node::Char(c) => *c,
                    Node::Newline => '\n',
                    _ => panic!("partial parsed circuit"),
                })
                .collect();
            assert_eq!(literal, source);
        }
    }
}
#[test]
fn meters_keep_their_terminals_labels_and_distinct_source_types() {
    let c = circuit::parse(&env(r"\draw (0,0) to[I] (0,3) to[ammeter=$A_1$,*-o] (3,3)
            to[voltmeter,l_=$U$] (3,0) to[V] (0,0);"))
    .unwrap();
    let [i, a, v, source] = c.segments.as_slice() else {
        panic!("expected four branches")
    };
    assert_eq!(i.kind, "I");
    assert_eq!(source.kind, "V");
    assert_eq!(a.kind, "ammeter");
    assert_eq!(a.marks, ('*', 'o'));
    assert_eq!(a.labels[0].text, "A_(1)");
    assert_eq!(v.kind, "voltmeter");
    assert_eq!(v.labels[0].text, "U");
    assert_eq!(v.labels[0].side, -1.);
    assert_eq!(
        (a.end, v.start),
        (circuit::Point(3., 3.), circuit::Point(3., 3.))
    );
}

#[test]
fn polynomial_plots_keep_separate_paths_and_the_exact_extremum() {
    use circuit::Point;
    let graph = circuit::parse(&env(
        r"\draw[domain=-1:2] plot (\x,{-0.5 * \x^2 + 0.25*\x + 1});
        \draw[domain=0:4] plot (\x,{2-\x});
        \draw[domain=-1:1] plot (\x,{\x*\x});",
    ))
    .unwrap();
    assert!(graph.segments.is_empty());
    assert_eq!(graph.plots.len(), 3);
    assert!(graph.plots[0].contains(&Point(0.25, 1.03125)));
    assert_eq!(graph.plots[1], [Point(0., 2.), Point(4., -2.)]);
    assert_eq!(graph.plots[2][32], Point(0., 0.));
}

#[test]
fn invalid_or_over_budget_plots_reject_the_whole_drawing() {
    for plot in [
        r"\draw[domain=0:0] plot (\x,{1});",
        r"\draw[domain=2:-2] plot (\x,{1});",
        r"\draw[domain=-2:NaN] plot (\x,{1});",
        r"\draw[domain=-2:2] plot (\x,{1 2});",
        r"\draw[domain=-2:2] plot (\x,{1++2});",
        r"\draw[domain=-2:2] plot (\x,{1+});",
        r"\draw[domain=-2:2] plot (\x,{1/\x});",
        r"\draw[domain=-2:2] plot (\x,{1/\x^2});",
        r"\draw[domain=-2:2] plot (\x,{\x^-2});",
        r"\draw[domain=0:1] plot (\x,{0.001/(\x-0.3)^2});",
        r"\draw[domain=0:1] plot (\x,{0.01/abs(\x-0.3)});",
        r"\draw[domain=0:1] plot (\x,{ln((\x-0.3)^2)});",
        r"\draw[domain=0:1] plot (\x,{0.001*abs(\x-0.3)^-1});",
        r"\draw[domain=-2:2] plot (\x,{tan(\x)});",
        r"\draw[domain=0:0.5] plot (\x,{tan(1.5+0.072*exp(-(900*(\x-0.0039))^2))});",
        r"\draw[domain=0:25] plot (\x,{sin(20*\x)});",
        r"\draw[domain=-1:2] plot (\x,{ln(\x)});",
        r"\draw[domain=0:2] plot (\x,{ln(\x)});",
        r"\draw[domain=0.5:2] plot (\x,{ln(\x r)});",
        r"\draw[domain=-1:2] plot (\x,{sqrt(\x)});",
        r"\draw[domain=0:360] plot (\x,{sin(\x)});",
        r"\draw[domain=\x:2] plot (\x,{\x});",
        r"\draw[domain=-2:2] plot (\x,{\x^0.5});",
        r"\draw[domain=-2:2] plot (\x,{(\x-0.5)^-1});",
        r"\draw[domain=-2:2] plot (\x,{1e3});",
        r"\draw[dashed] (0,0) to[R] (2,0);",
        r"\draw[dashed, ->, domain=0:1] plot (\x,{\x});",
        r"\draw[domain=-2:2] plot (\y,{\x});",
        r"\draw[domain=-2:2] plot (\x,{500*\x^2});",
        // The peak exceeds 1000 although every regular sample is in range.
        r"\draw[domain=0:1] plot (\x,{-1000*\x^2+10*\x+1000});",
    ] {
        assert!(
            circuit::parse(&env(&format!(r"\draw (0,0) -- (1,0);{plot}"))).is_none(),
            "{plot}"
        );
    }
    let plot = r"\draw[domain=0:1] plot (\x,{3});";
    assert!(circuit::parse(&env(&plot.repeat(8))).is_some());
    assert!(circuit::parse(&env(&plot.repeat(9))).is_none());
    assert!(circuit::parse(&env(&format!("[flowchart]{plot}"))).is_none());
}

#[test]
fn plot_coordinates_rectangle_and_circle_parse_with_strict_bounds() {
    use circuit::Point;
    let diagram = circuit::parse(&env(r"\draw[thick] plot coordinates {
            % measured points
            (0,0) (1,0.5) (2,2.5) (3,4)
        };
        \draw (0,0) rectangle (2,1.5) node[above right]{$B$};
        \draw (1,1) circle (0.75) node[above]{$O$};
        \draw (2,-1) circle % inline comment
            [radius = 1.2];"))
    .unwrap();
    assert_eq!(diagram.plots.len(), 3);
    assert_eq!(
        diagram.plots[0],
        [Point(0., 0.), Point(1., 0.5), Point(2., 2.5), Point(3., 4.)]
    );
    assert_eq!(diagram.plots[1].len(), 65);
    assert_eq!(diagram.plots[1].first(), diagram.plots[1].last());
    assert_eq!(diagram.plots[2].len(), 65);
    assert_eq!(diagram.plots[2].first(), diagram.plots[2].last());
    assert_eq!(diagram.segments.len(), 4);
    assert_eq!(
        diagram
            .segments
            .iter()
            .map(|s| (s.start, s.end))
            .collect::<Vec<_>>(),
        [
            (Point(0., 0.), Point(2., 0.)),
            (Point(2., 0.), Point(2., 1.5)),
            (Point(2., 1.5), Point(0., 1.5)),
            (Point(0., 1.5), Point(0., 0.)),
        ]
    );
    assert_eq!(diagram.decorations[0].point, Point(2., 1.5));
    assert_eq!(diagram.decorations[1].point, Point(1., 1.));

    // Valid budgets: 16 plots/circles total, 128 coordinate points, 32 rectangles (= 128 segments).
    let pts_128 = (0..128)
        .map(|i| format!("({i},{})", i % 5))
        .collect::<Vec<_>>()
        .join(" ");
    assert!(circuit::parse(&env(&format!(r"\draw plot coordinates {{ {pts_128} }};"))).is_some());
    assert!(circuit::parse(&env(&r"\draw (0,0) circle (0.5);".repeat(16))).is_some());
    assert!(circuit::parse(&env(&r"\draw (0,0) circle (0.5);".repeat(17))).is_none());
    assert!(circuit::parse(&env(&r"\draw (0,0) rectangle (1,1);".repeat(32))).is_some());
    assert!(circuit::parse(&env(&r"\draw (0,0) rectangle (1,1);".repeat(33))).is_none());
    // Existing domain= cap remains 8 regardless of order, while total plots can reach 16.
    let domain_first = format!(
        "{}{}",
        r"\draw[domain=0:1] plot (\x,{3});".repeat(8),
        r"\draw (0,0) circle (0.5);".repeat(8)
    );
    let circles_first = format!(
        "{}{}",
        r"\draw (0,0) circle (0.5);".repeat(8),
        r"\draw[domain=0:1] plot (\x,{3});".repeat(8)
    );
    let too_many_domain = format!(
        "{}{}",
        r"\draw (0,0) circle (0.5);".repeat(2),
        r"\draw[domain=0:1] plot (\x,{3});".repeat(9)
    );
    assert!(circuit::parse(&env(&domain_first)).is_some());
    assert!(circuit::parse(&env(&circles_first)).is_some());
    assert!(circuit::parse(&env(&too_many_domain)).is_none());

    // Rejections: flowchart, arrows, degenerate shapes, out-of-range values, bad syntax.
    let pts_129 = (0..129)
        .map(|i| format!("({i},0)"))
        .collect::<Vec<_>>()
        .join(" ");
    for invalid in [
        r"\draw plot coordinates { (0,0) };".to_owned(),
        format!(r"\draw plot coordinates {{ {pts_129} }};"),
        r"\draw[->] plot coordinates { (0,0) (1,1) };".to_owned(),
        r"\draw plot coordinates { (0,0) junk (1,1) };".to_owned(),
        r"\draw plot coordinates { (0,0) (1001,0) };".to_owned(),
        r"\draw plot coordinates { (0,0) (1e2,0) };".to_owned(),
        r"\draw (0,0) rectangle (0,2);".to_owned(),
        r"\draw (0,0) rectangle (2,0);".to_owned(),
        r"\draw[->] (0,0) rectangle (2,2);".to_owned(),
        r"\draw (0,0) circle (0.04);".to_owned(),
        r"\draw (0,0) circle (-1);".to_owned(),
        r"\draw (0,0) circle (501);".to_owned(),
        r"\draw (999,0) circle (2);".to_owned(),
        r"\draw (0,0) circle (1cm);".to_owned(),
        r"\draw (0,0) circle[radius=1,foo];".to_owned(),
        r"\draw[->] (0,0) circle (1);".to_owned(),
        r"[flowchart]\draw plot coordinates { (0,0) (1,1) };".to_owned(),
        r"[flowchart]\draw (0,0) rectangle (2,2);".to_owned(),
        r"[flowchart]\draw (0,0) circle (1);".to_owned(),
    ] {
        assert!(circuit::parse(&env(&invalid)).is_none(), "{invalid}");
    }
    let nodes = text::parse(&env(r"\draw (0,0) circle (1cm);"));
    assert!(!matches!(nodes.as_slice(), [Node::Circuit(_)]));
}

#[test]
fn elementary_functions_and_dashed_paths_sample_and_preserve_poles() {
    use circuit::{DashStyle, Point};
    let graph = circuit::parse(&env(r"\draw[domain=-pi:pi] plot (\x,{sin(\x)});
        \draw[dashed, domain=-pi:pi] plot (\x,{cos(\x r)});
        \draw[domain=-1:2, densely dashed] plot (\x,{exp(-\x)});
        \draw[domain=0.5:3] plot (\x,{e^-\x^2});
        \draw[domain=0.5:3] plot (\x,{ln(\x)});
        \draw[domain=-1:1] plot (\x,{sqrt(1-\x^2)});
        \draw[domain=0.5:4] plot (\x,{1/\x});
        \draw[domain=-2:2] plot (\x,{-\x^2 + abs(\x)});
        \draw[dashed] (1,0) -- (1,1);
        \draw[densely dashed, ->] (0,0) -- (2,0);"))
    .unwrap();
    assert_eq!(graph.plots.len(), 8);
    assert_eq!(
        graph.plot_dashes,
        vec![
            DashStyle::Solid,
            DashStyle::Dashed,
            DashStyle::DenselyDashed,
            DashStyle::Solid,
            DashStyle::Solid,
            DashStyle::Solid,
            DashStyle::Solid,
            DashStyle::Solid,
        ]
    );
    assert!(graph.plots[0].contains(&Point(0., 0.)));
    assert!((graph.plots[1][0].1 + 1.).abs() < 1e-4);
    assert!((graph.plots[3][0].1 - (-0.25f32).exp()).abs() < 1e-4);
    assert!((graph.plots[4][0].1 - 0.5f32.ln()).abs() < 1e-4);
    assert!((graph.plots[5][0].1).abs() < 1e-5);
    assert!((graph.plots[6][0].1 - 2.).abs() < 1e-4);
    assert!((graph.plots[7][0].1 + 2.).abs() < 1e-4);
    assert_eq!(graph.segments.len(), 2);
    assert_eq!(graph.segments[0].dash, DashStyle::Dashed);
    assert!(!graph.segments[0].end_arrow);
    assert_eq!(graph.segments[1].dash, DashStyle::DenselyDashed);
    assert!(graph.segments[1].end_arrow);
    assert!(circuit::parse(&env(r"\draw[domain=0:2] plot (\x,{0.2/(\x^2-2*\x+1.05)});")).is_some());
    assert!(
        circuit::parse(&env(
            r"\draw[domain=0.5:1] plot (\x,{sin(cos(tan(exp(ln(\x)))))});"
        ))
        .is_some()
    );
    assert!(
        circuit::parse(&env(
            r"[flowchart]\draw (0,0) node[rectangle]{A};\draw (4,0) node[rectangle]{B};\draw[dashed, ->] (0,0) -- (4,0);"
        ))
        .is_some_and(|c| c.segments[0].dash == DashStyle::Dashed && c.segments[0].end_arrow)
    );
}

#[test]
fn relative_coordinates_reference_and_named_coordinates_remain_exact() {
    let source =
        env(r"\coordinate (a) at (1,2);\draw (a) -- +(2,0) -- +(0,2) -- ++(3,0) -- ++(0,3);");
    let circuit = circuit::parse(&source).unwrap();
    let ends: Vec<_> = circuit.segments.iter().map(|s| s.end).collect();
    assert_eq!(
        ends,
        vec![
            circuit::Point(3., 2.),
            circuit::Point(1., 4.),
            circuit::Point(4., 2.),
            circuit::Point(4., 5.)
        ]
    );
}

#[test]
fn framed_nodes_are_opt_in_and_keep_named_edges_and_conditions() {
    let body = r"\coordinate (rhs) at (4,1);
        \draw (0,0) node[rectangle]{B3}; \draw (rhs) node[diamond]{B5};
        \draw[->] (0,0) -| (rhs) node[midway,left]{$t\neq 0$};";
    assert!(circuit::parse(&env(body)).is_none());
    let graph = circuit::parse(&env(&format!("[flowchart]{body}"))).unwrap();
    assert!(graph.flowchart);
    assert_eq!(graph.decorations[2].text, "t≠ 0");
    assert_eq!(graph.segments[1].end, circuit::Point(4., 1.));
    assert!(graph.segments[1].end_arrow);
}
#[test]
fn flowchart_conditions_follow_their_wire_without_moving_its_endpoint() {
    let source = env(r"\draw[->] (0,0) -- (4,2) node[midway,above] {$i\le10$}
        |- (8,6) node[right,midway] {$i\geq1$} -- (10,6) node {end};");
    let c = circuit::parse(&source).unwrap();
    let labels: Vec<_> = c
        .decorations
        .iter()
        .map(|d| (d.point, d.kind.as_str(), d.text.as_str()))
        .collect();
    assert_eq!(
        labels,
        [
            (circuit::Point(2., 1.), "above", "i≤10"),
            (circuit::Point(4., 6.), "right", "i≥1"),
            (circuit::Point(10., 6.), "", "end")
        ]
    );
    assert!(c.segments.last().unwrap().end_arrow);
    assert!(matches!(
        text::parse(&source).as_slice(),
        [Node::Circuit(_)]
    ));
    for extra in [
        r"\draw (3,3) node[midway] {x};",
        r"\draw (1,1) -- (2,2) node[midway,rotate] {x};",
    ] {
        assert!(circuit::parse(&env(&format!(r"\draw (0,0) -- (1,0);{extra}"))).is_none());
    }
}

#[test]
fn unknown_topology_and_budgets_preserve_the_whole_environment() {
    for body in [
        r"\draw (0,0) to[R] (2,0);\foreach \x in{1}{x}",
        r"\draw (0,0) to[R,mirror] (2,0);",
        r"\draw (NaN,0) -- (2,0);",
        r"\draw (1001,0) -- (2,0);",
        r"\draw (0,0) to[R,l=$\unknown{a}$] (2,0);",
        r"\draw (0,0) -- (0,0);",
    ] {
        assert!(circuit::parse(&env(body)).is_none(), "{body}");
    }
    let segments = (0..129)
        .map(|i| format!("\\draw ({i},0) -- ({},0);", i + 1))
        .collect::<String>();
    assert!(circuit::parse(&env(&segments)).is_none());
    assert!(circuit::parse(&env(&" ".repeat(32768))).is_none());
}
#[test]
fn circuit_is_not_interpreted_inside_code_fences() {
    let source = format!("```tex\n{}\n```", env(r"\draw (0,0) to[R] (2,0);"));
    assert!(
        !text::parse(&source)
            .iter()
            .any(|n| matches!(n, Node::Circuit(_)))
    );
}
#[test]
fn comments_do_not_end_a_diagram_and_text_remains_around_it() {
    let source = format!(
        "Before\n{}\nAfter",
        env("% fake \\end{circuitikz}\n\\draw (0,0) to[R] (2,0);")
    );
    let nodes = text::parse(&source);
    assert_eq!(
        nodes
            .iter()
            .filter(|n| matches!(n, Node::Circuit(_)))
            .count(),
        1
    );
    assert!(matches!(nodes.first(), Some(Node::Char('B'))));
    assert!(matches!(nodes.last(), Some(Node::Char('r'))));
}
#[test]
fn source_and_label_directions_are_explicit_and_math_labels_normalize() {
    assert!(circuit::parse(&env(r"\draw (0,0) to[R,i=$i$,v=$u$] (4,0);")).is_none());
    let c = circuit::parse(&env(
        r"[RPvoltages]\draw (0,0) to[R,l=$R_{in}=\frac{1}{\omega C}$,i=$i$,v=$u$] (4,0);",
    ))
    .unwrap();
    assert_eq!(c.segments[0].labels[0].text, "R_(in)=(1)/(ω C)");
    assert_eq!(c.segments[0].labels[1].direction, 1.);
    assert_eq!(c.segments[0].labels[2].direction, -1.);
    let c = circuit::parse(&env(r"\draw (0,0) to[V,i^<=$i$,v_>=$u$] (4,0);")).unwrap();
    assert_eq!(c.segments[0].labels[0].direction, -1.);
    assert_eq!(c.segments[0].labels[1].direction, 1.);
}

#[test]
fn labels_support_bounded_units_degree_and_fraction_without_guessing() {
    for (raw, want) in [
        (r"\SI{4.7}{\kilo\ohm}", "4.7 kΩ"),
        (r"\si{\micro\farad}", "μF"),
        (r"45^\circ", "45°"),
        (r"\sqrt{R^2+X^2}", "√(R^(2)+X^(2))"),
        (r"R_{in}=\frac1{\omega C}", "R_(in)=(1)/(ω C)"),
    ] {
        let c = circuit::parse(&env(&format!(r"\draw (0,0) to[R,l=${raw}$] (4,0);"))).unwrap();
        assert_eq!(c.segments[0].labels[0].text, want, "{raw}");
    }
    for raw in [
        r"\SI{NaN}{\ohm}",
        r"\SI{inf}{\ohm}",
        r"\SI{1e3}{\ohm}",
        r"\si{\unknown}",
        r"\sqrt[3]{x}",
        r"\begin{array}{c}x\end{array}",
    ] {
        assert!(
            circuit::parse(&env(&format!(r"\draw (0,0) to[R,l=${raw}$] (4,0);"))).is_none(),
            "{raw}"
        );
    }
}

#[test]
fn component_equals_label_shorthand_keeps_values_and_rejects_conflicting_components() {
    let source = env(r"\draw (0,0) to[R=$R_1$] (3,0) to[C={$100\,\mathrm{nF}$}] (6,0);");
    let c = circuit::parse(&source).unwrap();
    assert_eq!(c.segments[0].kind, "R");
    assert_eq!(c.segments[0].labels[0].text, "R_(1)");
    assert_eq!(c.segments[1].kind, "C");
    assert_eq!(c.segments[1].labels[0].text, "100 nF");
    assert!(circuit::parse(&env(r"\draw (0,0) to[R=$R$,C] (3,0);")).is_none());
}

#[test]
fn greek_variants_remain_distinct_physics_variables() {
    let source = env(
        r"\draw (0,0) to[R,l=$\phi,\varphi,\epsilon,\varepsilon,\theta,\vartheta,\rho,\varrho$] (4,0);",
    );
    let c = circuit::parse(&source).unwrap();
    assert_eq!(c.segments[0].labels[0].text, "ϕ,φ,ϵ,ε,θ,ϑ,ρ,ϱ");
    let source = env(r"\draw (0,0) to[L,l=$\Phi_{m}+\Psi+\Theta+\Sigma+\psi+\eta$] (4,0);");
    let c = circuit::parse(&source).unwrap();
    assert_eq!(c.segments[0].labels[0].text, "Φ_(m)+Ψ+Θ+Σ+ψ+η");
}

#[test]
fn circuit_unit_aliases_keep_labels_and_topology_consistent() {
    let diagram = |resistor: &str, capacitor: &str| {
        env(&format!(
            r"\draw (0,0) to[R,l=${resistor}$] (4,0) to[C,l=${capacitor}$] (4,3) -- (0,3) -- (0,0);"
        ))
    };
    let expected =
        circuit::parse(&diagram(r"\SI{4.7}{\kilo\ohm}", r"\SI{10}{\micro\farad}")).unwrap();
    assert_eq!(expected.segments[0].labels[0].text, "4.7 kΩ");
    assert_eq!(expected.segments[1].labels[0].text, "10 μF");
    for (resistor, capacitor) in [
        (r"\qty{4.7}{\kilo\ohm}", r"\qty{10}{\micro\farad}"),
        (r"\SI{4.7}{kΩ}", r"\SI{10}{μF}"),
        (r"\SI{4.7}{k\Omega}", r"\SI{10}{\mu F}"),
    ] {
        assert_eq!(
            text::parse(&diagram(resistor, capacitor)),
            [Node::Circuit(expected.clone())],
            "{resistor}, {capacitor}"
        );
    }
    for (ohm, farad) in [("kΩ", "µF"), ("kΩ", "μF")] {
        let resistor = format!("4.7 {ohm}");
        let capacitor = format!("10 {farad}");
        let direct = text::parse(&diagram(&resistor, &capacitor));
        assert!(matches!(direct.as_slice(), [Node::Circuit(_)]));
        assert_eq!(
            text::parse(&diagram(
                &format!(r"\qty{{4.7}}{{{ohm}}}"),
                &format!(r"\qty{{10}}{{{farad}}}"),
            )),
            direct
        );
    }
    for (label, expected) in [
        (r"\unit{kΩ}", "kΩ"),
        (r"\unit{µF}", "µF"),
        (r"\unit{\mu F}", "μF"),
        (r"\si{\micro\farad}", "μF"),
        (r"\mathrm{\mu{}F}\cdot\mathrm{s}", "μF·s"),
    ] {
        let source = env(&format!(r"\draw (0,0) -- (4,0) node {{${label}$}};"));
        let c = circuit::parse(&source).unwrap_or_else(|| panic!("unsupported label: {label}"));
        assert_eq!(c.decorations[0].text, expected, "{label}");
    }
    for label in [
        r"\qty{NaN}{\ohm}",
        r"\unit{\unknown}",
        r"\qty[mode=text]{4.7}{\ohm}",
    ] {
        let source = diagram(label, "C");
        assert_eq!(
            text::parse(&source),
            source.chars().map(Node::Char).collect::<Vec<_>>(),
            "{label}"
        );
    }
}

#[test]
fn upright_micro_unit_spaces_only_delimit_control_words() {
    let label = |source: &str| {
        circuit::parse(&env(&format!(r"\draw (0,0) to[C,l={{{source}}}] (4,0);")))
            .map(|drawing| drawing.segments[0].labels[0].text.clone())
    };
    for (source, expected) in [
        (r"$100\,\mathrm{\mu F}$", "100 μF"),
        (r"\(100\,\mathrm {\mu  V}\)", "100 μV"),
        (r"$100\,\mathrm{\mu Hz}$", "100 μHz"),
        (r"$100\,\mathrm{\mu{}F}$", "100 μF"),
        (r"$100\,\mathrm{\mu\ F}$", "100 μ F"),
        (r"$100\,\mathrm{\mu\,F}$", "100 μ F"),
        (r"$\qty{100}{\micro\farad}$", "100 μF"),
        (r"$t\neq 0$", "t≠ 0"),
        (r"$\text{100 μ F}$", "100 μ F"),
        (r"$\text{\mathrm{\mu F}}$", "μ F"),
        (r"$\mathrm{\mu Field}$", "μ Field"),
        (r"100\,\mathrm{\mu F}", "100 μ F"),
        ("100 μ F", "100 μ F"),
        ("100 μF", "100 μF"),
    ] {
        assert_eq!(label(source).as_deref(), Some(expected), "{source}");
    }
    assert_eq!(label("$100\\,\\mathrm{\\mu\tF}$"), None);
}
