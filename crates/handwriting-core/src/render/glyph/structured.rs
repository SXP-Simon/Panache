use super::{Glyph, Glyphs, PositionedGlyph};
use crate::{
    Error, Result,
    text::{Arrow, BoxStyle, Node},
};

impl Glyphs<'_> {
    pub(super) fn annotated_arrow(
        &mut self,
        arrow: &Arrow,
        size: f32,
        depth: usize,
    ) -> Result<Glyph> {
        let label_size = (size * 0.62).round().max(8.).min(size);
        let above = self.math_sequence_at(&arrow.above, label_size, depth + 1)?;
        let below = self.math_sequence_at(&arrow.below, label_size, depth + 1)?;
        let pad = (size * 0.24).max(4.);
        let width = (size * 1.15)
            .max(16.)
            .max(above.mask.width().max(below.mask.width()) as f32 + 2. * pad);
        let variant = (self.math_writing_style == crate::MathWritingStyle::Loose)
            .then(|| self.next_symbol_variant());
        let shaft = self.pen.arrow(arrow.kind, size, width, variant)?;
        Self::annotate(shaft, above, below, size)
    }

    pub(super) fn stack(
        &mut self,
        base: &[Node],
        above: &[Node],
        below: &[Node],
        size: f32,
        depth: usize,
    ) -> Result<Glyph> {
        let label_size = (size * 0.60).round().max(8.).min(size);
        let base = self.math_sequence_at(base, size, depth + 1)?;
        let above = self.math_sequence_at(above, label_size, depth + 1)?;
        let below = self.math_sequence_at(below, label_size, depth + 1)?;
        Self::annotate(base, above, below, size)
    }

    fn annotate(base: Glyph, above: Glyph, below: Glyph, size: f32) -> Result<Glyph> {
        let gap = (size * 0.09).round().max(2.) as i32;
        let side = (size * 0.08).round().max(1.) as i32;
        let width = base
            .mask
            .width()
            .max(above.mask.width())
            .max(below.mask.width());
        let centered = |g: &Glyph| side + ((width - g.mask.width()) / 2) as i32 - g.left;
        let ax = centered(&above);
        let bx = centered(&below);
        let x = centered(&base);
        let ay = base.top - gap - above.bottom();
        let by = base.bottom() + gap - below.top;
        Self::compose_structure(
            width as f32 + (2 * side) as f32,
            vec![(base, x, 0), (above, ax, ay), (below, bx, by)],
        )
    }

    pub(super) fn boxed(
        &mut self,
        nodes: &[Node],
        style: BoxStyle,
        size: f32,
        depth: usize,
    ) -> Result<Glyph> {
        let body = self.sequence_at(nodes, size, depth + 1)?;
        let stroke = self.pen.thickness(size);
        let px = (size * 0.18).max(3.);
        let py = (size * 0.14).max(3.);
        let gap = if style == BoxStyle::Double {
            (size * 0.10).max(stroke + 2.)
        } else {
            0.
        };
        let side = stroke.ceil() + 1.;
        let right = side + body.mask.width() as f32 + 2. * (px + gap);
        let top = body.top as f32 - py - gap;
        let bottom = body.bottom() as f32 + py + gap;
        let mut paths = Vec::new();
        let mut border = |inset: f32| {
            let (l, r, t, b) = (side + inset, right - inset, top + inset, bottom - inset);
            for (a, z) in [
                ((l, t), (r, t)),
                ((r, t), (r, b)),
                ((r, b), (l, b)),
                ((l, b), (l, t)),
            ] {
                if style == BoxStyle::Dashed {
                    let length = (z.0 - a.0).hypot(z.1 - a.1);
                    let n = (length / (size * 0.30).max(5.)).round().max(2.) as usize;
                    let point = |t: f32| (a.0 + (z.0 - a.0) * t, a.1 + (z.1 - a.1) * t);
                    for i in 0..n {
                        paths.push(vec![
                            point(i as f32 / n as f32),
                            point((i as f32 + 0.60) / n as f32),
                        ]);
                    }
                } else {
                    paths.push(vec![a, z]);
                }
            }
        };
        border(0.);
        if style == BoxStyle::Double {
            border(gap);
        }
        let advance = right + side;
        let frame = self.pen.draw(size, advance, &paths)?;
        let x = (side + gap + px).round() as i32 - body.left;
        Self::compose_structure(advance, vec![(body, x, 0), (frame, 0, 0)])
    }

    fn compose_structure(advance: f32, children: Vec<PositionedGlyph>) -> Result<Glyph> {
        if children.iter().map(|(g, _, _)| g.mask.len()).sum::<usize>() > 16_000_000 {
            return Err(Error::new("invalid_layout", "数学子结构超过内存预算"));
        }
        Self::compose(advance, children, vec![])
    }
}
