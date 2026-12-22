//! Reproducible document import -> real renderer evidence; works on the baseline too.
use handwriting_core::{
    Cancellation, FontBook, LayoutStyle, Limits, Parameters, RenderRequest, document, export,
    render,
};
use sha2::{Digest, Sha256};
use std::{env, fs, path::PathBuf};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = env::args_os().skip(1).collect::<Vec<_>>();
    if args.len() != 4 {
        return Err("usage: stem_import_evidence INPUT OUTPUT_DIR FONT_DIR VERSION_LABEL".into());
    }
    let input = PathBuf::from(&args[0]);
    let output = PathBuf::from(&args[1]);
    let font_dir = PathBuf::from(&args[2]);
    fs::create_dir_all(&output)?;
    let bytes = fs::read(&input)?;
    let source = document::extract(&input.to_string_lossy(), &bytes, &Limits::default())?;
    fs::write(output.join("extract.txt"), &source)?;
    let font_name = "云烟体.ttf";
    let primary = FontBook::load(&fs::read(font_dir.join(font_name))?)?;
    let fonts = FontBook::with_text_fallbacks(primary, &source, |name| {
        let bytes = fs::read(font_dir.join(name))
            .map_err(|e| handwriting_core::Error::new("font_read", e.to_string()))?;
        Ok(Some(FontBook::load(&bytes)?))
    })?;
    let params = Parameters {
        layout_style: LayoutStyle::Homework,
        width: Some(1200),
        height: Some(1697),
        font_size: 33.,
        line_spacing: 58.,
        left_margin: 48.,
        right_margin: 48.,
        top_margin: 40.,
        bottom_margin: 55.,
        underlined: true,
        font_size_sigma: 0.,
        word_spacing_sigma: 0.,
        line_spacing_sigma: 0.,
        perturb_x_sigma: 0.,
        perturb_y_sigma: 0.,
        perturb_theta_sigma: 0.,
        ink_depth_sigma: 0.,
        strikethrough_probability: 0.,
        preview: false,
        seed: 20261210,
        ..Parameters::default()
    };
    let params_json = serde_json::to_value(&params)?;
    let request = RenderRequest {
        text: source.clone(),
        params,
        fonts,
        background: None,
        extra_backgrounds: Vec::new(),
        limits: Limits::default(),
    };
    let mut pages = Vec::new();
    render(&request, &Cancellation::default(), |index, image| {
        let filename = format!("page-{}.png", index + 1);
        let png = export::png(&image)?;
        fs::write(output.join(&filename), &png)
            .map_err(|e| handwriting_core::Error::new("evidence_write", e.to_string()))?;
        pages.push(
            serde_json::json!({"file":filename, "sha256":format!("{:x}", Sha256::digest(&png))}),
        );
        Ok(())
    })?;
    fs::write(
        output.join("manifest.json"),
        serde_json::to_vec_pretty(&serde_json::json!({
            "input":input.to_string_lossy(), "input_sha256":format!("{:x}", Sha256::digest(&bytes)),
            "version_label":args[3].to_string_lossy(), "font":font_name,
            "parameters":params_json, "extracted_chars":source.chars().count(),
            "extract_sha256":format!("{:x}", Sha256::digest(source.as_bytes())), "pages":pages
        }))?,
    )?;
    println!(
        "{}: {} pages -> {}",
        input.display(),
        pages.len(),
        output.display()
    );
    Ok(())
}
