use handwriting_core::text::{Node, parse};
fn main() {
    let circuit = r"\begin{circuitikz}\draw (0,0) to[short,*-*] (1,0);\end{circuitikz}";
    println!(
        "direct circuit: {}",
        matches!(parse(circuit).as_slice(), [Node::Circuit(_)])
    );
    for (name, text) in [
        ("backslash", circuit.replace('\\', r"\\")),
        ("unicode", circuit.replace('\\', r"\u005c")),
        ("integral", "∫x".to_string()),
    ] {
        let src=r#"⟦ diagram: {"grid":[2,3],"nodes":[[0,0,"A"],[1,1,"B"]],"edges":[{"from":0,"to":1,"labels":[{"text":"@", "sloped":true}]}]} ⟧"#.replace('@',&text);
        let nodes = parse(&src);
        println!(
            "{name} top nodes {}, circuit={}",
            nodes.len(),
            nodes.iter().any(|v| matches!(v, Node::Circuit(_)))
        );
        if let [Node::Diagram(d)] = nodes.as_slice() {
            let body = &d.arrows[0].labels[0].body;
            println!(
                "{name}: sloped={}, chars={}, label_circuit={}",
                d.arrows[0].labels[0].sloped,
                body.len(),
                body.iter().any(|v| matches!(v, Node::Circuit(_)))
            );
        }
    }
}
