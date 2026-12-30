//! Reproduce the same handwriting in a two-page project and as a single selected page.
#[path = "support/diagram_fonts.rs"]
mod diagram_fonts;
use handwriting_core::{
    Cancellation, Limits, Parameters, RenderRequest, export,
    fonts::LatinFont,
    render,
    writerstudio::{self, Compensation, Mode, Options},
};
use std::{env, fs, path::PathBuf};

const NOTE: &str = r#"伏安法测电阻　Lab 01
保持温度不变，调节电压，记录电流。
欧姆定律　R = (U)/(I)
⟦ ── ; | 电压 U (V) | 电流 I (A) | 电阻 R (Ω) | ; ── ; | 1.0 | 0.10 | 10.0 | ; ╌╌ ; | 2.0 | 0.20 | 10.0 | ; ╌╌ ; | 3.0 | 0.30 | 10.0 | ; ── ⟧
实验电路
\begin{circuitikz}
\draw (0,0) to[V,l=$U$] (0,3) to[R,l=$R$] (5,3) to[ammeter] (5,0) -- (0,0);
\end{circuitikz}
结论　电压加倍，电流也随之加倍。
---
实验记录　Lab 02
温度随时间的变化
横轴为时间 t，纵轴为温度 T。
\begin{circuitikz}
\draw[->] (-0.5,0) -- (8,0) node[right]{t};
\draw[->] (0,-0.5) -- (0,4) node[above]{T};
\draw[dashed] (0,3) -- (4,3) -- (4,0);
\draw plot coordinates {(0,0) (2,1) (4,3) (6,2) (7,3.5)};
\end{circuitikz}
观察　曲线先上升，随后回落。
思考　怎样求出平均升温速率？
平均速率　v = (ΔT)/(Δt)"#;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = env::args().skip(1);
    let dir = PathBuf::from(
        args.next()
            .ok_or("usage: writerstudio_book NEW_DIR [MODE] [COMPENSATION] [SEED]")?,
    );
    let mode: Mode = serde_json::from_value(args.next().unwrap_or_else(|| "hybrid".into()).into())?;
    let compensation: Compensation =
        serde_json::from_value(args.next().unwrap_or_else(|| "off".into()).into())?;
    let seed = args.next().map(|s| s.parse()).transpose()?.unwrap_or(23);
    fs::create_dir(&dir)?;
    let request = RenderRequest {
        text: NOTE.into(),
        fonts: diagram_fonts::for_text("李国夫手写体.ttf", NOTE)?,
        background: None,
        extra_backgrounds: vec![],
        limits: Limits::default(),
        params: Parameters {
            width: Some(1480),
            height: Some(2100),
            font_size: 62.,
            line_spacing: 105.,
            left_margin: 145.,
            right_margin: 115.,
            top_margin: 135.,
            bottom_margin: 85.,
            strikethrough_probability: 0.,
            perturb_theta_sigma: 0.025,
            font_size_sigma: 1.,
            hand_drawn_tables: true,
            latin_font: Some(LatinFont::Kalam),
            latin_digits: true,
            latin_font_scale: 95,
            preview: false,
            transparent_background: true,
            seed,
            ..Parameters::default()
        },
    };
    let cancel = Cancellation::default();
    render(&request, &cancel, |i, im| {
        fs::write(dir.join(format!("page-{}.png", i + 1)), export::png(&im)?)
            .map_err(|e| handwriting_core::Error::new("storage_failed", e.to_string()))
    })?;
    for (page, name) in [(None, "both"), (Some(2), "second")] {
        let opts = Options {
            width_mm: 148.,
            pen_mm: 0.35,
            compensation,
            mode,
            dot_dab: false,
            page,
        };
        let book = writerstudio::generate(&request, opts, &cancel, |_| Ok(()))?;
        let file = fs::File::create_new(dir.join(format!("{name}.wsproj")))?;
        book.write(file, &cancel)?;
    }
    Ok(())
}
