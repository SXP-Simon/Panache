// Append to diagram/tests.rs only in a throwaway checkout, then run the
// matching test with --nocapture. No extension of the document grammar.
#[test]
fn inspect_turned_junctions_for_review() {
    let source = r"\begin{circuitikz}\draw (0,0) to[short,*-*] (1,0);\end{circuitikz}";
    let circuit = Node::Circuit(text::circuit::parse(source).unwrap());
    let mut glyphs = Glyphs::new(&FONT);
    glyphs.record_native(true);
    let large = glyphs
        .math_sequence_at(&[circuit], 30. * TURN_SAMPLES as f32, 1)
        .unwrap();
    for angle in [-0.57_f32, 0.71] {
        let glyph = turned(large.clone(), angle).unwrap();
        let native = glyph.native.unwrap();
        let record = serde_json::json!({
            "angle": angle, "width": glyph.mask.width(), "height": glyph.mask.height(),
            "samples": TURN_SAMPLES, "mask": glyph.mask.as_raw(),
            "dots": native.dots, "lines": native.paths
        });
        println!("TURN_SAMPLE {record}");
    }
}
