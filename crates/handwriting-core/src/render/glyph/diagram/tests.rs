use super::layout::{Arrangement, Measures, Point, Route, Tag, closer_than};
use super::*;
use crate::{
    MathWritingStyle,
    render::glyph::tests::book,
    text::{self, Node, diagram::Placement},
};

// Load the same font once, but keep per-case pen and layout state independent.
static FONT: std::sync::LazyLock<crate::FontBook> = std::sync::LazyLock::new(|| book("云烟体"));

fn parse(json: &str) -> Diagram {
    match text::parse(&format!("⟦ diagram: {json} ⟧")).as_slice() {
        [Node::Diagram(diagram)] => diagram.clone(),
        other => panic!("{other:?}"),
    }
}

fn fixtures() -> Vec<(String, Diagram)> {
    let cases: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../../../../tests/fixtures/commutative-diagrams.json"
    ))
    .unwrap();
    cases
        .iter()
        .map(|case| {
            let nodes = text::parse(case["prepared"].as_str().unwrap());
            let [Node::Diagram(diagram)] = nodes.as_slice() else {
                panic!("{} did not parse", case["id"])
            };
            (case["id"].as_str().unwrap().into(), diagram.clone())
        })
        .collect()
}

fn settled(diagram: &Diagram, tightness: f32) -> (Arrangement, Measures) {
    let book = FONT.clone();
    let written = Glyphs::new(&book).write_formulas(diagram, 48., 0).unwrap();
    let plan = Arrangement::settle(diagram, &written.measures, tightness);
    (plan, written.measures)
}

fn ends(route: &Route) -> (Point, Point) {
    (route.points[0], *route.points.last().unwrap())
}

/// Positive when `p` lies to the left of travel, with y pointing down.
fn left_of(route: &Route, p: Point) -> f32 {
    let (a, b) = ends(route);
    (b.1 - a.1) * (p.0 - a.0) - (b.0 - a.0) * (p.1 - a.1)
}

fn separate(a: &Tag, b: &Tag) -> bool {
    !closer_than(&a.corners(), &b.corners(), 0.)
}

#[test]
fn labels_stay_on_their_side_of_arrows_in_every_direction() {
    for (row, column) in [
        (0, 1),
        (0, 2),
        (1, 2),
        (2, 2),
        (2, 1),
        (2, 0),
        (1, 0),
        (0, 0),
    ] {
        let d = parse(&format!(
            r#"{{"grid":[1.8,2.4],"nodes":[[1,1,"A"],[{row},{column},"B"]],"edges":[{{"from":0,"to":1,"labels":[{{"text":"long+label"}},{{"text":"g","side":"right"}}]}}]}}"#
        ));
        let (plan, _) = settled(&d, 1.);
        let route = &plan.routes[0];
        let (a, b) = ends(route);
        assert_eq!((b.0 - a.0).abs() > 1., column != 1, "{row},{column}");
        assert_eq!((b.0 - a.0) > 1., column > 1);
        assert_eq!((b.1 - a.1) > 1., row > 1);
        let [left, right] = plan.tags[0].as_slice() else {
            panic!()
        };
        assert!(left_of(route, left.center) > 0., "{row},{column}");
        assert!(left_of(route, right.center) < 0., "{row},{column}");
        for tag in [left, right] {
            assert!(!tag.touches(&route.points, 1.), "{row},{column}");
        }
    }
}

#[test]
fn long_sloped_labels_leave_their_own_arrow_uncrossed() {
    let targets = [
        (0, 1),
        (0, 2),
        (1, 2),
        (2, 2),
        (2, 1),
        (2, 0),
        (1, 0),
        (0, 0),
    ];
    let sides = [
        r#""left""#,
        r#""right""#,
        r#"{"toward":[0,1]}"#,
        r#"{"toward":[0,-1]}"#,
        r#"{"toward":[1,0]}"#,
        r#"{"toward":[-1,-1]}"#,
    ];
    for text in ["g∘f", "long+label", "Hom(A⊗B, C⊗D)+Hom(A, D)"] {
        let sample = |(row, column): (i32, i32), bend: i32, side: &str| {
            parse(&format!(
                r#"{{"grid":[1.8,2.4],"nodes":[[1,1,"A"],[{row},{column},"B"]],"edges":[{{"from":0,"to":1,"bend":{bend},"labels":[{{"text":"{text}","side":{side},"sloped":true}}]}}]}}"#
            ))
        };
        // The writing is the same everywhere, so measure it once.
        let (_, m) = settled(&sample((0, 1), 0, sides[0]), 1.);
        for target in targets {
            for bend in [-60, -30, -12, 0, 12, 30, 60] {
                for side in sides {
                    let d = sample(target, bend, side);
                    let case = format!("{text} toward {target:?}, bend {bend}, side {side}");
                    let plan = Arrangement::settle(&d, &m, 1.);
                    let (route, tag) = (&plan.routes[0], &plan.tags[0][0]);
                    assert!(!tag.touches(&route.points, 1.), "{case}");
                    assert!(plan.crowded(&d, &m).is_empty(), "{case}");
                    let middle = route.at_distance(route.length() / 2.);
                    let lean = left_of(route, tag.center) - left_of(route, middle);
                    if side == sides[0] || side == sides[1] {
                        assert_eq!(lean > 0., side == sides[0], "{case}");
                    }
                }
            }
        }
    }
}

#[test]
fn a_long_label_inside_a_bend_opens_the_gap_instead_of_joining_the_row() {
    let bent = |bend: i32, side: &str, sloped: bool| {
        parse(&format!(
            r#"{{"grid":[1.8,2.4],"nodes":[[0,0,"A"],[0,1,"B"]],"edges":[{{"from":0,"to":1,"bend":{bend},"labels":[{{"text":"x+y+z+u+v+w","side":"{side}","sloped":{sloped}}}]}}]}}"#
        ))
    };
    let (_, m) = settled(&bent(60, "right", true), 1.);
    for sloped in [true, false] {
        for (bend, side, inward) in [(60, "right", 1.), (-60, "left", -1.)] {
            let plan = Arrangement::settle(&bent(bend, side, sloped), &m, 1.);
            let (route, tag) = (&plan.routes[0], &plan.tags[0][0]);
            assert!(!tag.touches(&route.points, 1.));
            assert!(left_of(route, tag.center) * inward > 0., "{bend} {sloped}");
        }
    }
}

#[test]
fn a_row_is_level_and_bends_turn_toward_the_requested_side() {
    let d = parse(
        r#"{"grid":[1.8,2.4],"nodes":[[0,0,"X_{0}"],[0,1,"y"],[0,2,"Z²"]],"edges":[{"from":0,"to":1},{"from":1,"to":2},{"from":0,"to":2,"bend":-35},{"from":0,"to":2,"bend":35}]}"#,
    );
    let (plan, m) = settled(&d, 1.);
    let level = plan.routes[0].points[0].1;
    for route in &plan.routes[..2] {
        assert!(route.points.iter().all(|p| (p.1 - level).abs() < 0.01));
    }
    let lowest = |r: &Route| r.points.iter().map(|p| p.1).fold(f32::MIN, f32::max);
    let highest = |r: &Route| r.points.iter().map(|p| p.1).fold(f32::MAX, f32::min);
    assert!(lowest(&plan.routes[2]) > level + m.size * 0.8);
    assert!(highest(&plan.routes[3]) < level - m.size * 0.8);
    assert!(plan.single_row);
}

#[test]
fn a_row_shares_the_text_baseline_and_taller_diagrams_center_on_the_axis() {
    let book = FONT.clone();
    let mut glyphs = Glyphs::new(&book);
    let letters = ["A", "g"].map(|s| glyphs.math_sequence_at(&text::parse(s), 48., 0).unwrap());
    let grid = |row: usize, column: usize| {
        parse(&format!(
            r#"{{"grid":[1.8,2.4],"nodes":[[0,0,"A"],[{row},{column},"g"]],"edges":[{{"from":0,"to":1,"line":"none"}}]}}"#
        ))
    };
    let row = glyphs.diagram(&grid(0, 1), 48., 0).unwrap();
    assert_eq!(row.top, letters.iter().map(|g| g.top).min().unwrap());
    assert_eq!(
        row.bottom(),
        letters.iter().map(Glyph::bottom).max().unwrap()
    );
    let column = glyphs.diagram(&grid(1, 0), 48., 0).unwrap();
    let axis = glyphs.pen.arrow_metrics(48.).0;
    assert!(((column.top + column.bottom()) as f32 / 2. - axis).abs() <= 1.);
}

#[test]
fn a_gentle_bend_and_a_straight_arrow_keep_separate_heads() {
    let d = parse(
        r#"{"grid":[1.8,3.6],"nodes":[[0,0,"X"],[0,1,"Y"],[0,2,"Z"]],"edges":[{"from":1,"to":2},{"from":0,"to":2,"bend":-10}]}"#,
    );
    let (plan, m) = settled(&d, 1.);
    let (a, b) = (ends(&plan.routes[0]).1, ends(&plan.routes[1]).1);
    assert!((a.0 - b.0).hypot(a.1 - b.1) >= m.wing * 2.5);
}

#[test]
fn long_labels_open_only_the_gap_they_need() {
    let with = |label: &str| {
        parse(&format!(
            r#"{{"grid":[1.8,2.4],"nodes":[[0,0,"A"],[0,1,"B"],[0,2,"C"]],"edges":[{{"from":0,"to":1,"labels":[{{"text":"{label}"}}]}},{{"from":1,"to":2,"labels":[{{"text":"g"}}]}}]}}"#
        ))
    };
    let span = |plan: &Arrangement, i: usize| plan.routes[i].length();
    let (short, _) = settled(&with("f"), 1.);
    let wide = with("Hom(A⊗B, C⊗D)+Hom(A, D)");
    let (long, m) = settled(&wide, 1.);
    assert!(span(&long, 0) > span(&short, 0) * 1.5);
    assert!((span(&long, 1) - span(&short, 1)).abs() < 1.);
    assert!(long.crowded(&wide, &m).is_empty());
}

#[test]
fn explicit_coordinates_keep_their_proportions_and_point_up() {
    let (_, d) = fixtures()
        .into_iter()
        .find(|(id, _)| id == "prism")
        .unwrap();
    assert_eq!((d.objects.len(), d.arrows.len()), (6, 9));
    assert_eq!(d.placement, Placement::Plane);
    for tightness in [1., 0.55] {
        let (plan, _) = settled(&d, tightness);
        let at = |i: usize| plan.frames[i].center;
        let unit = (at(1).0 - at(0).0) / (d.objects[1].at.0 - d.objects[0].at.0);
        for (object, frame) in d.objects.iter().zip(&plan.frames) {
            assert!((frame.center.0 - at(3).0 - object.at.0 * unit).abs() < 0.1);
            assert!((frame.center.1 - at(3).1 + object.at.1 * unit).abs() < 0.1);
        }
    }
}

#[test]
fn every_sample_settles_without_a_collision_at_either_density() {
    for (id, d) in fixtures() {
        for tightness in [1., 0.55] {
            let (plan, m) = settled(&d, tightness);
            assert!(plan.crowded(&d, &m).is_empty(), "{id} at {tightness}");
            let tags: Vec<_> = plan.tags.iter().flatten().collect();
            for (i, a) in tags.iter().enumerate() {
                assert!(tags[..i].iter().all(|b| separate(a, b)), "{id}");
            }
        }
    }
}

#[test]
fn tight_pages_reduce_the_writing_instead_of_overflowing() {
    let book = FONT.clone();
    for (id, d) in fixtures() {
        let mut glyphs = Glyphs::new(&book);
        let natural = glyphs.diagram(&d, 48., 0).unwrap();
        let (width, height) = natural.mask.dimensions();
        let (width, height) = (width as f32 * 0.6, height as f32 * 0.6);
        for room in [(width, f32::INFINITY), (f32::INFINITY, height)] {
            glyphs.page_room = room;
            let tight = glyphs.diagram(&d, 48., 0).unwrap();
            assert!(
                tight.advance <= room.0 && tight.mask.height() as f32 <= room.1,
                "{id}"
            );
            assert!(tight.mask.pixels().any(|p| p[0] > 200), "{id}");
        }
    }
}

#[test]
fn writing_near_the_smallest_size_survives_a_tight_page() {
    let book = FONT.clone();
    let d = parse(
        r#"{"grid":[1.8,2.4],"nodes":[[0,0,"X+Y"],[0,1,"Z"]],"edges":[{"from":0,"to":1,"labels":[{"text":"f"}]}]}"#,
    );
    for size in [1., 7.5, 8., 8.01, 8.5, 8.99, 9., 9.5] {
        let mut glyphs = Glyphs::new(&book);
        let natural = glyphs.diagram(&d, size, 0).unwrap();
        glyphs.page_room = (natural.mask.width() as f32 * 0.4, f32::INFINITY);
        let tight = glyphs.diagram(&d, size, 0).unwrap();
        assert!(tight.mask.pixels().any(|p| p[0] > 100), "{size}");
        assert!(tight.mask.width() <= natural.mask.width(), "{size}");
    }
}

fn ink(json: &str, style: MathWritingStyle) -> u64 {
    let book = FONT.clone();
    let mut glyphs = Glyphs::new(&book);
    glyphs.math_writing_style = style;
    let glyph = glyphs.diagram(&parse(json), 48., 0).unwrap();
    glyph.mask.pixels().map(|p| u64::from(p[0])).sum()
}

#[test]
fn line_styles_change_the_ink_they_describe() {
    let edge = |style: &str| {
        format!(
            r#"{{"grid":[1.8,4],"nodes":[[0,0,"A"],[0,1,"B"]],"edges":[{{"from":0,"to":1{style}}}]}}"#
        )
    };
    for style in [MathWritingStyle::Neat, MathWritingStyle::Loose] {
        let amount = |options: &str| ink(&edge(options), style);
        let solid = amount("");
        let hidden = amount(r#","line":"none""#);
        let dashed = amount(r#","line":"dashed""#);
        let dotted = amount(r#","line":"dotted""#);
        assert!(hidden < dotted && dotted < dashed && dashed < solid);
        assert!(amount(r#","line":"double""#) > solid);
        assert!(amount(r#","head":"none""#) < solid);
        assert!(amount(r#","head":"two""#) > solid);
        for tail in ["arrow", "feather", "bar", "hook-left", "hook-right"] {
            assert!(amount(&format!(r#","tail":"{tail}""#)) > solid, "{tail}");
        }
    }
}

#[test]
fn a_crossing_arrow_interrupts_only_the_one_below_it() {
    let cross = |over: bool| {
        parse(&format!(
            r#"{{"nodes":[[0,0,"A"],[6,0,"B"],[3,3,"C"],[3,-3,"D"]],"edges":[{{"from":0,"to":1}},{{"from":2,"to":3,"over":{over}}}]}}"#
        ))
    };
    let book = FONT.clone();
    let glyphs = Glyphs::new(&book);
    let strokes = |d: &Diagram| {
        let (plan, m) = settled(d, 1.);
        glyphs.arrow_strokes(d, &plan, &m).len()
    };
    // Shaft and head of both arrows, plus one more piece where the first is cut.
    assert_eq!(strokes(&cross(false)), 4);
    assert_eq!(strokes(&cross(true)), 5);
}

#[test]
fn dashes_reach_both_ends_of_the_shaft() {
    let route = Route {
        points: vec![(0., 0.), (103., 0.)],
    };
    let mut strokes = Vec::new();
    route.dashes(15., 0.56, &mut strokes);
    assert_eq!(strokes[0][0], (0., 0.));
    assert!((strokes.last().unwrap().last().unwrap().0 - 103.).abs() < 0.01);
    for pair in strokes.windows(2) {
        assert!(pair[1][0].0 - pair[0].last().unwrap().0 > 3.);
    }
}

#[test]
fn small_double_arrows_clear_both_sides_of_the_ink() {
    let d = parse(
        r#"{"grid":[1.8,5],"nodes":[[0,0,"A"],[0,1,"B"]],"edges":[{"from":0,"to":1,"line":"double","labels":[{"text":"f"},{"text":"g","side":"right"}]}]}"#,
    );
    let book = FONT.clone();
    let m = Glyphs::new(&book)
        .write_formulas(&d, 8., 0)
        .unwrap()
        .measures;
    let plan = Arrangement::settle(&d, &m, 1.);
    for shift in [-1., 1.] {
        let shaft = plan.routes[0].shifted(shift * m.separation(Line::Double));
        for tag in &plan.tags[0] {
            assert!(!tag.touches(&shaft.points, m.stroke / 2.));
        }
    }
}

#[test]
fn descriptions_near_either_end_do_not_cover_arrowheads() {
    for pos in [0., 0.1, 0.9, 1.] {
        let mut d = parse(
            r#"{"grid":[1.8,2.4],"nodes":[[0,0,"A"],[0,1,"B"]],"edges":[{"from":0,"to":1,"tail":"arrow","head":"two","labels":[{"text":"f","side":"center"}]}]}"#,
        );
        d.arrows[0].labels[0].at = pos;
        let (_, mut m) = settled(&d, 1.);
        m.labels[0][0] = (32., 24.);
        let plan = Arrangement::settle(&d, &m, 1.);
        let mut marks = Vec::new();
        endpoints(&d.arrows[0], &plan.routes[0], &m, &mut marks);
        assert_eq!(marks.len(), 3);
        for mark in marks {
            assert!(!plan.tags[0][0].touches(&mark, m.stroke / 2.), "{pos}");
        }
    }
}

#[test]
fn seeded_paths_preserve_arrowheads_and_vary_both_straight_and_curved_shafts() {
    let (_, diagram) = fixtures()
        .into_iter()
        .find(|(id, _)| id == "bent-composite")
        .unwrap();
    let (plan, m) = settled(&diagram, 1.);
    let mut glyphs = Glyphs::new(&FONT);
    glyphs.pen.naturalness = 1.;
    for (index, route) in plan.routes.iter().enumerate() {
        let nominal = route.dense(0.8);
        glyphs.pen.seed = 42;
        let ink = glyphs.ink_route(route, &m, index);
        assert_eq!(ink, glyphs.ink_route(route, &m, index));
        assert_eq!(ink.len(), nominal.len());
        assert_ne!(ink, nominal);
        for (p, q) in ink.iter().zip(&nominal) {
            assert!((p.0 - q.0).hypot(p.1 - q.1) <= 2.11);
        }
        let collar = (m.barb / 0.8) as usize;
        assert_eq!(ink[..collar], nominal[..collar]);
        assert_eq!(ink[ink.len() - collar..], nominal[nominal.len() - collar..]);
        glyphs.pen.seed = 84;
        assert_ne!(ink, glyphs.ink_route(route, &m, index));
    }
}

#[test]
fn saved_diagrams_keep_their_original_shafts() {
    use crate::fine_edit::{Adjustments, LayoutVersion, key_for_version};
    let text =
        r#"⟦ diagram: {"grid":[2,2],"nodes":[[0,0,"A"],[0,1,"B"]],"edges":[{"from":0,"to":1}]} ⟧"#;
    let mut p = crate::Parameters {
        fine_edit: true,
        ..Default::default()
    };
    assert!(LayoutVersion::for_document(text, &p) == LayoutVersion::Fine31);
    p.fine_edits = Some(Adjustments {
        key: key_for_version(text, &p, LayoutVersion::Fine30),
        glyphs: vec![],
    });
    assert!(LayoutVersion::for_document(text, &p) == LayoutVersion::Fine30);
}

#[test]
fn turned_native_junctions_follow_their_wires_and_basis() {
    // Diagram labels currently accept inline math. Exercise the geometry
    // directly with a real circuit, without extending the label grammar.
    let source = r"\begin{circuitikz}\draw (0,0) to[short,*-*] (1,0);\end{circuitikz}";
    let circuit = Node::Circuit(text::circuit::parse(source).unwrap());
    let mut glyphs = Glyphs::new(&FONT);
    glyphs.record_native(true);
    let factor = TURN_SAMPLES as f32;
    let large = glyphs
        .math_sequence_at(&[circuit], 30. * factor, 1)
        .unwrap();
    let layer = large.native.as_ref().unwrap();
    let radius = (layer.dots[0][1].0 - layer.dots[0][0].0) / factor;
    for angle in [-0.57_f32, 0.71] {
        let glyph = turned(large.clone(), angle).unwrap();
        let layer = glyph.native.unwrap();
        assert_eq!(layer.dots.len(), 2);
        let wire = &layer.paths[0];
        let (sin, cos) = angle.sin_cos();
        for ([center, u, v], endpoint) in layer
            .dots
            .iter()
            .zip([wire.first().unwrap(), wire.last().unwrap()])
        {
            assert!((center.0 - endpoint.0).hypot(center.1 - endpoint.1) < 0.5);
            assert!(sample_coverage(&glyph.mask, center.0.into(), center.1.into()) > 0);
            for (p, dx, dy) in [(u, cos, -sin), (v, sin, cos)] {
                assert!((p.0 - center.0 - radius * dx).abs() < 1e-4);
                assert!((p.1 - center.1 - radius * dy).abs() < 1e-4);
            }
        }
    }
}
