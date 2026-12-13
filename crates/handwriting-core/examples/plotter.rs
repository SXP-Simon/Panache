//! Usage: cargo run -p handwriting-core --example plotter -- sheet.json new-directory
use handwriting_core::{Cancellation, render::plotter::Sheet};
use std::{env, fs, io::Read, path::PathBuf};

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let [input, output] = args.as_slice() else {
        return Err("用法：plotter <输入.json> <新输出目录>".into());
    };
    let mut data = Vec::new();
    fs::File::open(input)?.take(65537).read_to_end(&mut data)?;
    if data.len() > 65536 {
        return Err("输入文件超过 64 KiB".into());
    }
    let sheet: Sheet = serde_json::from_slice(&data)?;
    let (page, reference) = sheet.render(&Cancellation::default(), true)?;
    let output = PathBuf::from(output);
    fs::create_dir(&output)?;
    fs::write(output.join("plot.svg"), page.svg())?;
    fs::write(output.join("strokes.json"), serde_json::to_vec(&page)?)?;
    if let Some(reference) = reference {
        reference.save(output.join("native.png"))?;
    }
    page.preview().save(output.join("preview.png"))?;
    Ok(())
}

fn main() {
    if let Err(error) = run() {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
