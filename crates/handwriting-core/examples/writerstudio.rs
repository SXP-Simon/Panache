//! Convert a single transparent Panache PNG into a WriterStudio project.
use handwriting_core::{Cancellation, Limits, imaging, writerstudio};
use std::{
    env,
    fs::File,
    io::{BufWriter, Read, Write},
    path::PathBuf,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let [source, width, output, options @ ..] = args.as_slice() else {
        return Err(
            "usage: writerstudio INK.png PAPER_WIDTH_MM OUTPUT.wsproj [PEN_MM off|light|full|pressure]"
                .into(),
        );
    };
    let pen = match options {
        [] => writerstudio::Pen::default(),
        [diameter, mode] => writerstudio::Pen {
            diameter_mm: diameter.to_str().ok_or("invalid pen width")?.parse()?,
            compensation: serde_json::from_value(serde_json::Value::from(mode.to_str()))?,
        },
        _ => return Err("expected PEN_MM off|light|full|pressure".into()),
    };
    let path = PathBuf::from(output);
    if path.extension().is_none_or(|ext| ext != "wsproj") {
        return Err("expected a new .wsproj file".into());
    }
    let limits = Limits::default();
    let mut bytes = Vec::new();
    File::open(source)?
        .take(limits.max_file_bytes as u64 + 1)
        .read_to_end(&mut bytes)?;
    let ink = imaging::decode(&bytes, &limits)?.into_rgba8();
    let project = writerstudio::trace_with_pen(
        &ink,
        width.to_str().ok_or("invalid width")?.parse()?,
        pen,
        &Cancellation::default(),
    )?;
    let mut file = BufWriter::new(File::create_new(path)?);
    project.write(&mut file)?;
    file.flush()?;
    println!(
        "{} × {} mm, {} strokes ({} added), {:.1} mm of pen-down travel",
        project.width_mm,
        project.height_mm,
        project.stroke_count(),
        project.extra_strokes(),
        project.travel_mm()
    );
    Ok(())
}
