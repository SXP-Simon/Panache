//! Bounded single-page centerline export. Never trace a raster glyph.
use super::{Glyph, Glyphs, stroke};
use crate::{Cancellation, Error, FontBook, MathWritingStyle, Parameters, Result, text};
use image::GrayImage;
use serde::{Deserialize, Serialize};
use std::fmt::Write;

pub(super) type Paths = Vec<Vec<(f32, f32)>>;
const PX_PER_MM: f32 = 6.;
const MAX_POINTS: usize = 32_768;

pub(super) fn append(to: &mut Paths, from: &Paths, dx: f32, dy: f32) {
    to.extend(
        from.iter()
            .map(|path| path.iter().map(|&(x, y)| (x + dx, y + dy)).collect()),
    );
}

impl Glyph {
    pub(super) fn store_paths(&mut self, mut paths: Paths) {
        for p in paths.iter_mut().flatten() {
            p.0 -= self.left as f32;
            p.1 -= self.top as f32;
        }
        self.paths = Some(paths.into());
    }
}

#[derive(Deserialize)]
#[cfg_attr(feature = "local-fonts", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Sheet {
    pub width_mm: f64,
    pub height_mm: f64,
    pub pen_mm: f64,
    pub seed: u32,
    pub items: Vec<Item>,
}

#[derive(Deserialize)]
#[cfg_attr(feature = "local-fonts", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Item {
    pub x_mm: f32,
    pub y_mm: f32,
    /// Font em in millimeters. Circuit coordinates use 1.75 em per unit.
    pub em_mm: f32,
    /// One Unicode math line or one complete circuitikz environment.
    pub source: String,
}

#[derive(Serialize)]
pub struct Trajectory {
    unit: &'static str,
    origin: &'static str,
    width_mm: f64,
    height_mm: f64,
    pen_mm: f64,
    // Each polyline is one pen-down movement. Never connect neighboring rows.
    strokes: Vec<Vec<(f64, f64)>>,
}

fn invalid(message: &str) -> Error {
    Error::new("invalid_plot", message)
}

impl Sheet {
    /// Generate the same geometry for the CLI and local MCP. The optional mask
    /// is the original raster output used to compare against a constant-width pen.
    pub fn render(
        &self,
        cancel: &Cancellation,
        reference: bool,
    ) -> Result<(Trajectory, Option<GrayImage>)> {
        let valid_page = (10. ..=420.).contains(&self.width_mm)
            && (10. ..=594.).contains(&self.height_mm)
            && (0.1..=2.).contains(&self.pen_mm);
        if !valid_page
            || !(1..=64).contains(&self.items.len())
            || self
                .items
                .iter()
                .map(|item| item.source.len())
                .sum::<usize>()
                > 8192
        {
            return Err(invalid("纸张、笔宽、对象数量或源码长度超出绘图范围"));
        }
        let mut page = Trajectory {
            unit: "mm",
            origin: "top-left",
            width_mm: self.width_mm,
            height_mm: self.height_mm,
            pen_mm: self.pen_mm,
            strokes: Vec::new(),
        };
        let mut mask = reference.then(|| page.canvas());
        // Sample the existing compact Latin face for pen metrics only. No outline is exported.
        let fonts = FontBook::new(
            include_bytes!("../../../assets/latin/Handlee-Regular.ttf"),
            &[],
        )?;
        let mut glyphs = Glyphs::with_parameters(
            &fonts,
            &Parameters {
                math_writing_style: MathWritingStyle::Loose,
                seed: self.seed.into(),
                ..Default::default()
            },
        )?;
        glyphs.pen.record_paths = true;
        let mut points = 0;
        for (index, item) in self.items.iter().enumerate() {
            cancel.check()?;
            let g = item.glyph(&mut glyphs, index).map_err(|err| {
                Error::new(err.code, format!("第 {} 项：{}", index + 1, err.message))
            })?;
            let Some(lines) = g.paths else {
                return Err(invalid(&format!("第 {} 项没有完整的单线笔路", index + 1)));
            };
            let start = page.strokes.len();
            let radius = self.pen_mm / 2.;
            for line in lines.iter() {
                let mm = |p: f32, origin: f32| {
                    f64::from(((origin + (p + 0.5) / PX_PER_MM) * 1000.).round()) / 1000.
                };
                let mut stroke = Vec::new();
                for &(x, y) in line {
                    let p = (mm(x, item.x_mm), mm(y, item.y_mm));
                    if !(radius..=self.width_mm - radius).contains(&p.0)
                        || !(radius..=self.height_mm - radius).contains(&p.1)
                    {
                        return Err(invalid(&format!("第 {} 项笔迹越过纸张边缘", index + 1)));
                    }
                    if stroke.last() != Some(&p) {
                        stroke.push(p);
                    }
                }
                if stroke.len() > 1 {
                    points += stroke.len();
                    if points > MAX_POINTS {
                        return Err(invalid("轨迹采样点超过单页上限"));
                    }
                    page.strokes.push(stroke);
                }
            }
            if page.strokes.len() == start {
                return Err(invalid("对象没有可绘制的笔画"));
            }
            if let Some(canvas) = &mut mask {
                super::paste_mask(
                    canvas,
                    &g.mask,
                    (item.x_mm * PX_PER_MM).round() as i32,
                    (item.y_mm * PX_PER_MM).round() as i32,
                );
            }
        }
        if let Some(canvas) = &mut mask {
            image::imageops::invert(canvas);
        }
        Ok((page, mask))
    }
}

impl Item {
    fn glyph(&self, glyphs: &mut Glyphs<'_>, index: usize) -> Result<Glyph> {
        if !(2. ..=15.).contains(&self.em_mm)
            || !(0. ..=420.).contains(&self.x_mm)
            || !(0. ..=594.).contains(&self.y_mm)
        {
            return Err(invalid("请检查位置和字号"));
        }
        let size = self.em_mm * PX_PER_MM;
        glyphs.begin_unit(index);
        let source = self.source.trim();
        if source.starts_with(text::circuit::BEGIN) {
            let chart =
                text::circuit::parse(source).ok_or_else(|| invalid("不支持的电路或流程图语法"))?;
            return glyphs.circuit(&chart, size, 1);
        }
        if source.contains(['\n', '\r'])
            || source.contains(text::circuit::BEGIN)
            || source.chars().count() > 256
        {
            return Err(invalid("每项限一个完整图形或一行不超过 256 字符的数学符号"));
        }
        glyphs.math_sequence_at(&text::parse(source), size, 0)
    }
}

impl Trajectory {
    pub fn svg(&self) -> String {
        let (w, h) = (self.width_mm, self.height_mm);
        let mut out = format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w}mm" height="{h}mm" viewBox="0 0 {w} {h}" fill="none" stroke="#000" stroke-width="{}" stroke-linecap="round" stroke-linejoin="round">"##,
            self.pen_mm
        );
        for line in &self.strokes {
            out.push_str("\n<path d=\"");
            for (i, (x, y)) in line.iter().enumerate() {
                let cmd = if i == 0 { 'M' } else { 'L' };
                write!(out, "{cmd}{x} {y}").unwrap();
            }
            out.push_str("\"/>");
        }
        out.push_str("\n</svg>\n");
        out
    }

    fn canvas(&self) -> GrayImage {
        GrayImage::new(
            (self.width_mm * f64::from(PX_PER_MM)).ceil() as u32,
            (self.height_mm * f64::from(PX_PER_MM)).ceil() as u32,
        )
    }

    pub fn preview(&self) -> GrayImage {
        let mut mask = self.canvas();
        let pixel = |(x, y): (f64, f64)| (x as f32 * PX_PER_MM - 0.5, y as f32 * PX_PER_MM - 0.5);
        for line in &self.strokes {
            for pair in line.windows(2) {
                stroke::round_segment(
                    &mut mask,
                    pixel(pair[0]),
                    pixel(pair[1]),
                    self.pen_mm as f32 * PX_PER_MM,
                    0.,
                    false,
                );
            }
        }
        image::imageops::invert(&mut mask);
        mask
    }
}
