use super::Recorder;
use crate::{
    MathWritingStyle, Parameters,
    render::{
        glyph::{Glyph, Glyphs, tests::books},
        sample_coverage,
    },
    text::{self, Node},
};

/// Capturing pen movements must leave the normal page layout and every
/// raster sample intact. The centre of a stroke must still land on ink.
fn recorded(nodes: &[Node], size: f32, p: &Parameters) -> Glyph {
    let mut gs = Glyphs::with_parameters(&books()[0], p).unwrap();
    gs.written_math = true;
    let draw = |gs: &mut Glyphs<'_>| gs.unit(nodes, size, 13).unwrap();
    let normal = draw(&mut gs);
    assert!(normal.native.is_none());
    gs.record_native(true);
    let g = draw(&mut gs);
    assert_eq!(
        (normal.top, normal.left, normal.advance),
        (g.top, g.left, g.advance)
    );
    assert_eq!(normal.mask, g.mask);
    let layer = g.native.as_ref().expect("native ink");
    assert!(!layer.is_empty());
    for line in &layer.paths {
        for &(x, y) in line {
            let (x, y) = (f64::from(x), f64::from(y));
            assert!(sample_coverage(&g.mask, x, y) > 0, "empty at {x},{y}");
        }
    }
    if let Some(mask) = &layer.residual {
        assert_eq!(mask.dimensions(), g.mask.dimensions());
        assert!(mask.iter().any(|&a| a > 0));
        assert!(mask.iter().zip(g.mask.iter()).all(|(a, b)| a <= b));
    }
    g
}

#[test]
fn text_is_kept_once_even_where_a_line_crosses_it() {
    let mut gs = Glyphs::new(&books()[0]);
    gs.record_native(true);
    let letter = gs.glyph('甲', 41.).unwrap();
    assert!(letter.native.is_none());
    let x = letter.left + letter.mask.width() as i32 / 2;
    let top = letter.top - 10;
    let bottom = letter.bottom() + 12;
    let wire = gs
        .pen
        .draw_round(
            2.5,
            0.,
            &[vec![(x as f32, top as f32), (x as f32, bottom as f32)]],
        )
        .unwrap();
    assert!(wire.native.as_ref().unwrap().residual.is_none());
    let mut g = Glyphs::compose(90., vec![(letter.clone(), 0, 0), (wire, 0, 0)], vec![]).unwrap();
    let layer = g.native.as_ref().unwrap();
    let mut expected = image::GrayImage::new(g.mask.width(), g.mask.height());
    crate::render::paste_mask(
        &mut expected,
        &letter.mask,
        letter.left - g.left,
        letter.top - g.top,
    );
    assert_eq!(layer.residual.as_ref(), Some(&expected));
    let first = ((x - g.left) as f32, (top - g.top) as f32);
    assert_eq!(
        layer.paths[0],
        vec![first, (first.0, (bottom - g.top) as f32)]
    );
    let (w, h) = g.mask.dimensions();
    g.resize_mask(16, 24, false);
    let resized = g.native.unwrap();
    assert_eq!(
        resized.residual.unwrap(),
        super::stroke::resize_coverage(&expected, 16, 24)
    );
    let p = resized.paths[0][0];
    assert!((p.0 - ((first.0 + 0.5) * 16. / w as f32 - 0.5)).abs() < 1e-5);
    assert!((p.1 - ((first.1 + 0.5) * 24. / h as f32 - 0.5)).abs() < 1e-5);
}

#[test]
fn plain_and_handwritten_grid_paths_do_not_retrace_cell_text_or_join_dashes() {
    for hand_drawn_tables in [false, true] {
        let p = Parameters {
            seed: 42,
            hand_drawn_tables,
            ..Default::default()
        };
        for size in [12., 64.] {
            let grid = |source: &str| {
                let g = recorded(&text::parse(source), size, &p);
                let layer = g.native.unwrap();
                let residual = layer.residual.unwrap();
                for &(x, y) in layer.paths.iter().flatten() {
                    assert_eq!(sample_coverage(&residual, x.into(), y.into()), 0);
                }
                layer.paths
            };
            let solid = grid("⟦ a | b ; ── ; c | d ⟧");
            let dashed = grid("⟦ ╌╌ ; ┆ a ┆ b ┆ ; ╌╌ ; ┆ c ┆ d ┆ ; ╌╌ ⟧");
            assert!((6..=10).contains(&solid.len()));
            assert!(dashed.len() > solid.len());
            assert!(dashed.iter().all(|path| path.len() <= 3));
            if hand_drawn_tables {
                assert_eq!(solid.iter().filter(|path| path.len() == 33).count(), 6);
            }
        }
    }
}

#[test]
fn fraction_and_diagram_keep_labels_separate_from_their_rules_and_arrows() {
    let arrow = text::parse(
        r#"⟦ diagram: {"grid":[2,3],"nodes":[[0,0,"A"],[0,1,"B"]],"edges":[{"from":0,"to":1,"labels":[{"text":"f"}]}]} ⟧"#,
    );
    let fraction = Node::Fraction(text::parse("U"), text::parse("I"));
    for math_writing_style in [MathWritingStyle::Neat, MathWritingStyle::Loose] {
        let p = Parameters {
            math_writing_style,
            math_pen_dynamics: true,
            ..Default::default()
        };
        let f = recorded(std::slice::from_ref(&fraction), 48., &p)
            .native
            .unwrap();
        assert_eq!(f.paths.len(), 1);
        assert!(f.residual.is_some());
        let diagram = recorded(&arrow, 40., &p).native.unwrap();
        assert!(diagram.paths.len() >= 2);
        assert!(diagram.residual.is_some());
    }
}

#[test]
fn solid_junction_records_one_disk_and_an_open_one_retains_the_gap() {
    let source = r"\begin{circuitikz}\draw (0,0) to[short,*-o] (4,0);\end{circuitikz}";
    let circuit = Node::Circuit(text::circuit::parse(source).unwrap());
    let p = Parameters {
        perturb_theta_sigma: 0.,
        perturb_x_sigma: 0.,
        perturb_y_sigma: 0.,
        ..Default::default()
    };
    let g = recorded(&[circuit], 40., &p);
    let n = g.native.unwrap();
    assert_eq!(n.paths.len(), 2);
    assert!(n.residual.is_none());
    assert_eq!(n.dots.len(), 1);
    let [center, u, v] = n.dots[0];
    assert!(center.0 < 15. && u.0 > center.0 && v.1 > center.1);
    assert_eq!(u.1, center.1);
    assert_eq!(v.0, center.0);
    assert!(sample_coverage(&g.mask, center.0.into(), center.1.into()) > 0);
    let ring = &n.paths[1];
    assert_eq!(ring.first(), ring.last());
    let left = ring.iter().map(|p| p.0).min_by(f32::total_cmp).unwrap();
    let right = ring.iter().map(|p| p.0).max_by(f32::total_cmp).unwrap();
    assert!((n.paths[0].last().unwrap().0 - left).abs() < 1.);
    assert_eq!(
        sample_coverage(&g.mask, ((left + right) / 2.).into(), ring[0].1.into()),
        0
    );
}

#[test]
fn a_port_cutting_a_disk_does_not_grow_a_solid_fill_again() {
    let source = r"\begin{circuitikz}\draw (0,0) -- (4,0);\draw (2,0) node[circ]{};\draw (2.06,0) node[ocirc]{};\end{circuitikz}";
    let circuit = Node::Circuit(text::circuit::parse(source).unwrap());
    let g = recorded(&[circuit], 62., &Parameters::default());
    let n = g.native.unwrap();
    assert!(n.dots.is_empty());
    assert!(n.residual.is_some_and(|mask| mask.iter().any(|&v| v > 0)));
}

#[test]
fn changing_capture_does_not_reuse_stale_glyphs_and_oversized_recordings_fall_back() {
    let mut gs = Glyphs::new(&books()[0]);
    for flag in [true, false, true] {
        gs.record_native(flag);
        let glyph = gs.glyph('∫', 48.).unwrap();
        assert_eq!(glyph.native.is_some(), flag);
        assert_eq!(gs.glyph('∫', 48.).unwrap().mask, glyph.mask);
    }
    let mut native = Recorder::new(true);
    native.line([(1., 1.), (2., 2.)].into_iter());
    native.line((0..200_000).map(|i| (i as f32, 0.)));
    assert!(native.finish().is_none());
}

#[test]
fn tilted_formula_labels_stay_on_their_ink_and_keep_their_text() {
    let arrow = text::parse(
        r#"⟦ diagram: {"grid":[2,3],"nodes":[[0,0,"A"],[1,1,"B"]],"edges":[{"from":0,"to":1,"labels":[{"text":"∫x","sloped":true}]}]} ⟧"#,
    );
    let p = Parameters::default();
    let diagram = recorded(&arrow, 50., &p).native.unwrap();
    assert!(diagram.paths.len() >= 3);
    assert!(diagram.residual.is_some());
    let root = Node::Radical(text::parse("12"), vec![]);
    let radical = recorded(&[root], 50., &p).native.unwrap();
    assert!(radical.residual.is_some());
}

#[test]
fn stationary_segments_only_retain_real_ink() {
    let mut mask = image::GrayImage::new(9, 6);
    for painted in [false, true] {
        mask[(2, 4)][0] = if painted { 187 } else { 0 };
        let mut rec = Recorder::new(true);
        rec.line([(0., 0.), (4., 0.)].into_iter());
        rec.line([(2., 4.); 3].into_iter());
        rec.line([(1., 1.), (1., 1.), (5., 1.)].into_iter());
        let ink = rec.finish_with_mask(&mask).unwrap();
        assert_eq!(
            ink.paths,
            [vec![(0., 0.), (4., 0.)], vec![(1., 1.), (5., 1.)]]
        );
        assert_eq!(ink.residual.as_ref(), painted.then_some(&mask));
    }
}

#[test]
fn even_an_isolated_nonfinite_point_discards_the_entire_recording() {
    for invalid in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        for line in [vec![(invalid, 2.)], vec![(1., 1.), (3., invalid)]] {
            let mut rec = Recorder::new(true);
            rec.line([(0., 0.), (4., 0.)].into_iter());
            rec.line(line.into_iter());
            assert!(rec.finish().is_none());
        }
    }
}

#[test]
fn stationary_pressure_only_paths_do_not_retrace_a_crossing_rule() {
    let mut gs = Glyphs::new(&books()[0]);
    gs.record_native(true);
    let g = gs
        .pen
        .draw_contact(
            1.,
            10.,
            &[vec![(0., 0.), (8., 0.)], vec![(4., 0.); 2]],
            Some(gs.touch_at('÷', 0)),
        )
        .unwrap();
    let layer = g.native.unwrap();
    assert_eq!(layer.paths.len(), 1);
    assert!(layer.residual.is_none());
}
