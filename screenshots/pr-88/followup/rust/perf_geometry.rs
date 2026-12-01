use handwriting_core::{
    Cancellation, FontBook, Limits, Parameters, RenderRequest, fine_edit, render,
};
use sha2::{Digest, Sha256};
use std::{fs, path::Path};
fn main() {
    let dir = Path::new("assets/font_assets");
    let mut files: Vec<_> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "ttf"))
        .collect();
    files.sort();
    let source="孤山寺北贾亭西，水面初平云脚低。拉丁 Abc 123。\n    xₙ²  √(a²+b²)  (a)/(b)  (AB)⃗\n⟦ a ┆ b ; ╌╌ ; c ┆ d ⟧\n细笔收锋与下一行，圈号⑩。\n".repeat(3);
    let cancel = Cancellation::default();
    for file in files {
        let fonts = FontBook::new(&fs::read(&file).unwrap(), &[]).unwrap();
        for (width, size, seed) in [(320, 20., 7), (640, 40., 42)] {
            for version in ["panache-fine-2", "panache-fine-3", "fresh"] {
                let mut p = Parameters {
                    width: Some(width),
                    height: Some(480),
                    font_size: size,
                    line_spacing: 1.5 * size,
                    top_margin: 24.,
                    bottom_margin: 24.,
                    left_margin: 20.,
                    right_margin: 20.,
                    font_size_sigma: 0.,
                    strikethrough_probability: 0.,
                    fine_edit: true,
                    seed,
                    ..Default::default()
                };
                if version != "fresh" {
                    let mut h = Sha256::new();
                    h.update(version.as_bytes());
                    h.update([0]);
                    h.update(source.as_bytes());
                    h.update([0, 0, 0]);
                    p.fine_edits = Some(fine_edit::Adjustments {
                        key: format!("{:x}", h.finalize()),
                        glyphs: vec![],
                    });
                }
                let request = RenderRequest {
                    text: source.clone(),
                    params: p,
                    fonts: fonts.clone(),
                    background: None,
                    limits: Limits::default(),
                };
                let pages = render::count_pages(&request, &cancel).unwrap();
                let mut hash = Sha256::new();
                render::render(&request, &cancel, |idx, img| {
                    hash.update(idx.to_le_bytes());
                    hash.update(img.as_raw());
                    Ok(())
                })
                .unwrap();
                for page in 1..=pages {
                    let (_, items) = fine_edit::inspect_page(&request, page, &cancel).unwrap();
                    hash.update(page.to_le_bytes());
                    for g in items {
                        hash.update(g.id.to_le_bytes());
                        hash.update(g.baseline.to_le_bytes());
                        if let Some(range) = g.source_utf16 {
                            for v in range {
                                hash.update(v.to_le_bytes())
                            }
                        }
                        for v in g.bounds {
                            hash.update(v.to_le_bytes())
                        }
                    }
                }
                println!(
                    "{} {width} {seed} {version} {pages} {:x}",
                    file.file_stem().unwrap().to_string_lossy(),
                    hash.finalize()
                );
            }
        }
    }
}
