use handwriting_core::{
    Cancellation, FontBook, Limits, Parameters, RenderRequest,
    fine_edit::Adjustments,
    generation::{Output, generate},
};
use sha2::{Digest, Sha256};
use std::{fs, path::Path};
fn main() {
    let (dir, version) = (
        std::env::args().nth(1).unwrap(),
        std::env::args().nth(2).unwrap(),
    );
    let text = "回退 ABC";
    let font = FontBook::load(&fs::read("assets/font_assets/云烟体.ttf").unwrap()).unwrap();
    let p = Parameters {
        fine_edit: true,
        ink_layers: true,
        english_spacing: true,
        monospaced: true,
        layout_style: handwriting_core::LayoutStyle::Homework,
        width: Some(320),
        height: Some(320),
        font_size: 28.,
        line_spacing: 45.,
        ..Default::default()
    };
    let mut req = RenderRequest {
        text: text.into(),
        params: p,
        fonts: FontBook::from_fonts(font, vec![]),
        limits: Limits::default(),
        background: None,
    };
    for v in [0, 2, 3] {
        if v != 0 {
            let mut h = Sha256::new();
            h.update(format!("panache-fine-{v}\0"));
            h.update(text);
            h.update([1, 1, 1]);
            req.params.fine_edits = Some(Adjustments {
                key: format!("{:x}", h.finalize()),
                glyphs: vec![],
            });
        }
        generate(
            &req,
            &Cancellation::default(),
            Output::InkLayers(&mut |i, page| {
                if i == 0 {
                    fs::write(
                        Path::new(&dir).join(format!("{version}-{v}.json")),
                        serde_json::to_vec(&page.fine.unwrap()).unwrap(),
                    )
                    .unwrap();
                }
                Ok(())
            }),
            |_| Ok(()),
        )
        .unwrap();
    }
}
