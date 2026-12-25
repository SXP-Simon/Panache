//! Compare identical geometry with different pen seeds and widths.
#[path = "support/diagram_fonts.rs"]
mod diagram_fonts;
use handwriting_core::{Cancellation, Limits, Parameters, RenderRequest, export, render};
use std::{env, fs, path::PathBuf};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let out = PathBuf::from(
        env::args_os()
            .nth(1)
            .ok_or("usage: pen_lines_gallery OUTPUT_DIR")?,
    );
    fs::create_dir_all(&out)?;
    let cases = [
        (
            "grid",
            "⟦ ── ; | 时间 ┆ 0 秒 ┆ 5 秒 ┆ 10 秒 | ; ╌╌ ; | 距离 ┆ 0 米 ┆ 4 米 ┆ 7 米 | ; ── ; | 速度 ┆ 0.8 ┆ 0.7 ┆ 0.6 | ; ── ⟧",
        ),
        (
            "data",
            r"\begin{circuitikz}
\draw[->] (-0.5,0) -- (8,0) node[right]{t};
\draw[->] (0,-0.5) -- (0,4) node[above]{s};
\draw[dashed] (0,3) -- (4,3) -- (4,0);
\draw plot coordinates {(0,0) (2,1) (4,3) (6,2) (7,3.5)};
\end{circuitikz}",
        ),
        (
            "curve",
            r"\begin{circuitikz}
\draw[->] (-3.8,0) -- (3.8,0) node[right]{x};
\draw[->] (0,-1.5) -- (0,1.5) node[above]{y};
\draw[dashed] (-3.14,1) -- (3.14,1);
\draw[domain=-pi:pi] plot (\x,{sin(\x)});
\end{circuitikz}",
        ),
        (
            "wires",
            r"\begin{circuitikz}\draw (0,0) to[V,l=$U$] (0,3) to[R,l=$R$] (6,3) to[C,l=$C$] (6,0) -- (0,0);\draw (3,0) node[ground]{};\end{circuitikz}",
        ),
        (
            "arrows",
            r#"⟦ diagram: {"grid":[3.5,2.4],"nodes":[[0,0,"A"],[0,1,"B"],[0,2,"C"]],"edges":[{"from":0,"to":1,"labels":[{"text":"f"}]},{"from":1,"to":2,"labels":[{"text":"g"}]},{"from":0,"to":2,"bend":-28,"labels":[{"text":"g∘f","side":"right"}]}]} ⟧"#,
        ),
    ];
    for (id, text) in cases {
        let fonts = diagram_fonts::for_text("云烟体.ttf", text)?;
        for (width, size, seed) in [(1200, 52., 42), (1200, 52., 84), (620, 32., 42)] {
            let request = RenderRequest {
                text: text.into(),
                fonts: fonts.clone(),
                background: None,
                extra_backgrounds: vec![],
                limits: Limits::default(),
                params: Parameters {
                    width: Some(width),
                    height: Some(840),
                    font_size: size,
                    line_spacing: size * 1.7,
                    left_margin: 30.,
                    right_margin: 30.,
                    top_margin: 32.,
                    bottom_margin: 32.,
                    background_ruled: false,
                    hand_drawn_tables: true,
                    perturb_theta_sigma: 0.05,
                    perturb_x_sigma: 3.,
                    perturb_y_sigma: 3.,
                    font_size_sigma: 0.,
                    strikethrough_probability: 0.,
                    preview: false,
                    seed,
                    ..Parameters::default()
                },
            };
            render(&request, &Cancellation::default(), |page, image| {
                fs::write(
                    out.join(format!("{id}-{width}-{seed}-{page}.png")),
                    export::png(&image)?,
                )
                .unwrap();
                Ok(())
            })?;
        }
    }
    Ok(())
}
