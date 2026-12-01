use handwriting_core::{
    Cancellation, FontBook, Limits, Parameters, RenderRequest, fine_edit, render,
};
use sha2::{Digest, Sha256};
use std::fs;

fn main() {
    let selected = std::env::args().nth(1);
    for label in [
        "sparse",
        "identity",
        "gray-cursive",
        "transparent",
        "layered",
        "depth-only",
    ] {
        if selected.as_deref().is_some_and(|arg| arg != label) {
            continue;
        }
        let sparse = label == "sparse";
        let face = if label == "gray-cursive" {
            "志莽行书"
        } else {
            "云烟体"
        };
        let fonts = FontBook::new(
            &fs::read(format!("assets/font_assets/{face}.ttf")).unwrap(),
            &[],
        )
        .unwrap();
        let text = if sparse {
            "湖\n\n·\n\n|".into()
        } else {
            "行书稀笔与连笔，西湖春景。秋水共长天一色。 abC 123。⑩\n⟦ a ┆ b ; ╌╌ ; c ┆ d ⟧\n\n"
                .repeat(4)
        };
        for fine in [false, true] {
            let mut p = Parameters {
                width: Some(if sparse { 1654 } else { 360 }),
                height: Some(if sparse { 2339 } else { 360 }),
                line_spacing: if sparse { 84. } else { 42. },
                font_size: if sparse { 21. } else { 31. },
                left_margin: if sparse { 732. } else { 12. },
                right_margin: 12.,
                top_margin: 15.,
                bottom_margin: 15.,
                word_spacing: if label == "gray-cursive" { -2. } else { 1. },
                fill: if label == "gray-cursive" {
                    [111, 113, 117, 193]
                } else {
                    [32, 95, 141, 167]
                },
                ink_layers: label == "layered",
                ink_opacity: 77,
                transparent_background: matches!(label, "sparse" | "transparent" | "layered"),
                underlined: label == "gray-cursive",
                fine_edit: fine,
                strikethrough_probability: 0.,
                seed: 733,
                ..Default::default()
            };
            if matches!(label, "identity" | "depth-only") {
                p.perturb_x_sigma = 0.;
                p.perturb_y_sigma = 0.;
                p.perturb_theta_sigma = 0.;
            }
            if label == "identity" {
                p.ink_depth_sigma = 0.;
            }
            if label == "layered" {
                p.ink_thickness = 0.3;
                p.ink_softness = 0.2;
            }
            let request = RenderRequest {
                text: text.clone(),
                params: p,
                fonts: fonts.clone(),
                limits: Limits::default(),
                background: None,
            };
            let cancel = Cancellation::default();
            let mut hash = Sha256::new();
            let pages = render(&request, &cancel, |n, img| {
                hash.update(n.to_le_bytes());
                hash.update(img.as_raw());
                Ok(())
            })
            .unwrap();
            if fine {
                for n in 1..=pages {
                    let (key, glyphs) = fine_edit::inspect_page(&request, n, &cancel).unwrap();
                    hash.update(key.as_bytes());
                    for g in glyphs {
                        hash.update(g.id.to_le_bytes());
                        for value in g.bounds {
                            hash.update(value.to_le_bytes());
                        }
                    }
                }
            }
            println!("{label} fine={fine} pages={pages} {:x}", hash.finalize());
        }
    }
}
