//! Offline deterministic AutoCAD DXF R12 (`AC1009`) 1:1 millimetre exporter
//! for laser/CNC/plotter CAD-CAM workflows (LightBurn, LaserGRBL, Inkscape,
//! LibreCAD, Fusion 360, QCAD, `ezdxf`).
//!
//! Emits pure ASCII R12 sections (`HEADER`, `TABLES`, `BLOCKS`, `ENTITIES`, `EOF`)
//! without `100` subclass markers, `5` entity handles, or `-0.0000` coordinates.
//! Distinct pen colors map onto `PEN_<k>_<HEX>` layers with nearest standard
//! AutoCAD Color Index (`1..=255`). Optional sheet/ruling guides reside on
//! layer `0_GUIDE` (ACI `8`) only when `include_guides` is `true`.
use super::{
    GcodeOrigin, Project, TwoPointAlign,
    gcode::{Transform, validate_rigid_transform},
    invalid, over_limit,
    plotter_json::{MAX_SUBDIVIDED_POINTS, subdivide_stroke, validate_max_segment},
    round_mm,
};
use crate::{Cancellation, Error, Result};
use serde::{Deserialize, Serialize};
use std::io::{self, Write};

const GUIDE_LAYER: &str = "0_GUIDE";
const GUIDE_ACI: u8 = 8;

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
#[cfg_attr(feature = "local-fonts", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct DxfConfig {
    #[serde(default)]
    pub origin: GcodeOrigin,
    #[serde(default)]
    pub offset_mm: [f64; 2],
    #[serde(default)]
    pub angle_deg: f64,
    #[serde(default)]
    pub two_point_align: Option<TwoPointAlign>,
    /// Optional machine bed limits `[width_mm, height_mm]` checked against
    /// transformed ink strokes before writing any bytes.
    #[serde(default)]
    pub bed_mm: Option<[f64; 2]>,
    /// Optional uniform arc-length subdivision step in millimetres (`0.1..=50.0`).
    #[serde(default)]
    pub max_segment_mm: Option<f64>,
    /// When `true`, emit non-ink sheet outline and ruled lines on layer `0_GUIDE` (ACI 8).
    /// Defaults to `false` so CAM importers only receive ink paths.
    #[serde(default)]
    pub include_guides: bool,
}

impl DxfConfig {
    pub fn validate(&self) -> Result<()> {
        if let Some([bw, bh]) = self.bed_mm
            && (!bw.is_finite()
                || !bh.is_finite()
                || !(10.0..=2000.0).contains(&bw)
                || !(10.0..=2000.0).contains(&bh))
        {
            return Err(invalid("机床行程 bed_mm 须在 10 到 2000 mm 之间"));
        }
        validate_max_segment(self.max_segment_mm)?;
        validate_rigid_transform(self.offset_mm, self.angle_deg, self.two_point_align)
    }
}

fn transformed_bounds(project: &Project, config: &DxfConfig) -> Option<[f64; 4]> {
    let tf = Transform::from_parts(
        project.width_mm,
        project.height_mm,
        config.offset_mm,
        config.angle_deg,
        config.two_point_align,
    );
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    );
    for stroke in &project.strokes {
        if stroke.pts.len() < 2 {
            continue;
        }
        for &pt in &stroke.pts {
            let [x, y] = tf.apply(pt, project.height_mm, config.origin);
            min_x = min_x.min(x);
            min_y = min_y.min(y);
            max_x = max_x.max(x);
            max_y = max_y.max(y);
        }
    }
    min_x.is_finite().then_some([
        round_mm(min_x),
        round_mm(min_y),
        round_mm(max_x),
        round_mm(max_y),
    ])
}

pub(super) fn check_bounds(project: &Project, config: &DxfConfig) -> Result<()> {
    let Some([bw, bh]) = config.bed_mm else {
        return Ok(());
    };
    let Some([min_x, min_y, max_x, max_y]) = transformed_bounds(project, config) else {
        return Ok(());
    };
    const EPS: f64 = 1e-4;
    if min_x < -EPS || min_y < -EPS || max_x > bw + EPS || max_y > bh + EPS {
        return Err(Error::new(
            "writerstudio_size",
            format!(
                "DXF 墨迹包围盒 ({:.2}..{:.2}, {:.2}..{:.2}) mm 超出机床行程 {} x {} mm",
                min_x, max_x, min_y, max_y, bw, bh
            ),
        ));
    }
    Ok(())
}

fn aci_rgb(index: u8) -> [u8; 3] {
    match index {
        1 => [255, 0, 0],
        2 => [255, 255, 0],
        3 => [0, 255, 0],
        4 => [0, 255, 255],
        5 => [0, 0, 255],
        6 => [255, 0, 255],
        7 => [255, 255, 255],
        8 => [128, 128, 128],
        9 => [192, 192, 192],
        10..=249 => {
            let offset = index - 10;
            let hue_idx = offset / 10;
            let shade_idx = offset % 10;
            let hue_deg = f64::from(hue_idx) * 15.0;
            let value = match shade_idx / 2 {
                0 => 1.0,
                1 => 0.65,
                2 => 0.50,
                3 => 0.35,
                _ => 0.25,
            };
            let sat = if shade_idx.is_multiple_of(2) {
                1.0
            } else {
                0.5
            };
            let sector = hue_deg / 60.0;
            let f = sector - sector.floor();
            let hi = value;
            let lo = value * (1.0 - sat);
            let dec = value * (1.0 - sat * f);
            let inc = value * (1.0 - sat * (1.0 - f));
            let (r, g, b) = match sector.floor() as u8 % 6 {
                0 => (hi, inc, lo),
                1 => (dec, hi, lo),
                2 => (lo, hi, inc),
                3 => (lo, dec, hi),
                4 => (inc, lo, hi),
                _ => (hi, lo, dec),
            };
            [
                (r * 255.0).round() as u8,
                (g * 255.0).round() as u8,
                (b * 255.0).round() as u8,
            ]
        }
        250 => [51, 51, 51],
        251 => [91, 91, 91],
        252 => [132, 132, 132],
        253 => [173, 173, 173],
        254 => [214, 214, 214],
        _ => [255, 255, 255],
    }
}

/// Map an sRGB color onto the nearest standard AutoCAD Color Index (`1..=255`).
/// Near-black inks map to `7` (AutoCAD's contrasting black/white foreground).
pub(super) fn rgb_to_aci([r, g, b]: [u8; 3]) -> u8 {
    if r.max(g).max(b) <= 28 {
        return 7;
    }
    let mut best_idx = 7u8;
    let mut best_dist = i64::MAX;
    for idx in 1u8..=255 {
        let [ar, ag, ab] = aci_rgb(idx);
        let dr = i64::from(r) - i64::from(ar);
        let dg = i64::from(g) - i64::from(ag);
        let db = i64::from(b) - i64::from(ab);
        let dist = dr * dr + dg * dg + db * db;
        if dist < best_dist {
            best_dist = dist;
            best_idx = idx;
        }
    }
    best_idx
}

fn fmt_mm(value: f64) -> String {
    let r = round_mm(value);
    if !r.is_finite() || r.abs() < 0.00005 {
        "0.0000".to_owned()
    } else {
        format!("{r:.4}")
    }
}

fn write_pair(out: &mut impl Write, code: i32, value: &str) -> io::Result<()> {
    writeln!(out, "{code:>3}\n{value}")
}

fn write_coord_3d(out: &mut impl Write, base_code: i32, [x, y]: [f64; 2]) -> io::Result<()> {
    write_pair(out, base_code, &fmt_mm(x))?;
    write_pair(out, base_code + 10, &fmt_mm(y))?;
    write_pair(out, base_code + 20, "0.0000")
}

fn pen_layer_name(slot_1based: usize, [r, g, b]: [u8; 3]) -> String {
    format!("PEN_{slot_1based}_{r:02X}{g:02X}{b:02X}")
}

enum DxfEntity {
    Polyline {
        layer: String,
        closed: bool,
        pts: Vec<[f64; 2]>,
    },
    Line {
        layer: String,
        a: [f64; 2],
        b: [f64; 2],
    },
}

fn transform_pt(
    tf: &Transform,
    pt: [f64; 2],
    height_mm: f64,
    origin: GcodeOrigin,
) -> Result<[f64; 2]> {
    let [x, y] = tf.apply(pt, height_mm, origin);
    if !x.is_finite() || !y.is_finite() {
        return Err(over_limit("DXF 轨迹坐标超出有效范围"));
    }
    Ok([round_mm(x), round_mm(y)])
}

fn dist(a: [f64; 2], b: [f64; 2]) -> f64 {
    (b[0] - a[0]).hypot(b[1] - a[1])
}

struct PreparedDxf {
    layers: Vec<(String, u8)>,
    entities: Vec<DxfEntity>,
    ext_min: [f64; 2],
    ext_max: [f64; 2],
    lim_min: [f64; 2],
    lim_max: [f64; 2],
}

fn prepare_entities(
    project: &Project,
    config: &DxfConfig,
    cancel: &Cancellation,
) -> Result<PreparedDxf> {
    if !project.width_mm.is_finite()
        || !project.height_mm.is_finite()
        || project.width_mm <= 0.0
        || project.height_mm <= 0.0
    {
        return Err(invalid("DXF 页面尺寸须为有限正毫米数"));
    }
    let tf = Transform::from_parts(
        project.width_mm,
        project.height_mm,
        config.offset_mm,
        config.angle_deg,
        config.two_point_align,
    );
    let mut palette: Vec<[u8; 3]> = project
        .page_meta
        .as_ref()
        .map(|m| m.pen_palette.clone())
        .unwrap_or_default();
    let mut used_layers: Vec<(usize, [u8; 3])> = Vec::new();
    let mut entities = Vec::with_capacity(project.strokes.len());
    let mut remaining_pts = MAX_SUBDIVIDED_POINTS;

    let mut ext_min = [f64::INFINITY, f64::INFINITY];
    let mut ext_max = [f64::NEG_INFINITY, f64::NEG_INFINITY];
    let mut touch_ext = |[x, y]: [f64; 2]| {
        ext_min[0] = ext_min[0].min(x);
        ext_min[1] = ext_min[1].min(y);
        ext_max[0] = ext_max[0].max(x);
        ext_max[1] = ext_max[1].max(y);
    };

    for (si, stroke) in project.strokes.iter().enumerate() {
        if si.is_multiple_of(256) {
            cancel.check()?;
        }
        if stroke.pts.len() < 2 {
            continue;
        }
        let color_idx = palette
            .iter()
            .position(|&c| c == stroke.color)
            .unwrap_or_else(|| {
                let pos = palette.len();
                palette.push(stroke.color);
                pos
            });
        let slot = color_idx + 1;
        if !used_layers.iter().any(|&(s, _)| s == slot) {
            used_layers.push((slot, stroke.color));
        }
        let layer = pen_layer_name(slot, stroke.color);

        let mut t_pts = Vec::with_capacity(stroke.pts.len() + 1);
        for &pt in &stroke.pts {
            t_pts.push(transform_pt(&tf, pt, project.height_mm, config.origin)?);
        }
        let want_closed = stroke.closed && t_pts.len() >= 3;
        if want_closed && dist(t_pts[0], *t_pts.last().unwrap()) > 1e-5 {
            t_pts.push(t_pts[0]);
        }
        let dummy_press = vec![0.0; t_pts.len()];
        let (mut pts, _) = subdivide_stroke(
            t_pts,
            dummy_press,
            config.max_segment_mm,
            &mut remaining_pts,
            cancel,
        )?;
        pts.dedup();
        if want_closed && pts.len() >= 3 && dist(pts[0], *pts.last().unwrap()) <= 1e-5 {
            pts.pop();
        }
        if pts.len() < 2 {
            continue;
        }
        let closed = want_closed && pts.len() >= 3;
        for &p in &pts {
            touch_ext(p);
        }
        entities.push(DxfEntity::Polyline { layer, closed, pts });
    }

    let corners = [
        [0.0, 0.0],
        [project.width_mm, 0.0],
        [project.width_mm, project.height_mm],
        [0.0, project.height_mm],
    ];
    let mut t_corners = Vec::with_capacity(4);
    let mut lim_min = [f64::INFINITY, f64::INFINITY];
    let mut lim_max = [f64::NEG_INFINITY, f64::NEG_INFINITY];
    for c in corners {
        let tc = transform_pt(&tf, c, project.height_mm, config.origin)?;
        lim_min[0] = lim_min[0].min(tc[0]);
        lim_min[1] = lim_min[1].min(tc[1]);
        lim_max[0] = lim_max[0].max(tc[0]);
        lim_max[1] = lim_max[1].max(tc[1]);
        t_corners.push(tc);
    }

    if config.include_guides {
        let mut sheet_ring = t_corners.clone();
        sheet_ring.push(t_corners[0]);
        let dummy = vec![0.0; sheet_ring.len()];
        let (mut sheet_pts, _) = subdivide_stroke(
            sheet_ring,
            dummy,
            config.max_segment_mm,
            &mut remaining_pts,
            cancel,
        )?;
        sheet_pts.dedup();
        if sheet_pts.len() >= 3 && dist(sheet_pts[0], *sheet_pts.last().unwrap()) <= 1e-5 {
            sheet_pts.pop();
        }
        if sheet_pts.len() >= 2 {
            for &p in &sheet_pts {
                touch_ext(p);
            }
            entities.push(DxfEntity::Polyline {
                layer: GUIDE_LAYER.to_owned(),
                closed: sheet_pts.len() >= 3,
                pts: sheet_pts,
            });
        }

        if let Some(meta) = &project.page_meta
            && meta.guide.style == "lines"
            && meta.guide.line_spacing.is_finite()
            && meta.guide.line_spacing > 0.0
            && meta.guide.top_margin.is_finite()
            && meta.guide.bottom_margin.is_finite()
            && meta.guide.left_margin.is_finite()
            && meta.guide.right_margin.is_finite()
        {
            let g = &meta.guide;
            let cols = super::page::grid_columns_top_left_mm(project.width_mm, meta);
            let mut row_y_bls: Vec<f64> = Vec::new();
            for k in 0u32..2000 {
                let y_bl = project.height_mm - g.top_margin - f64::from(k) * g.line_spacing;
                if y_bl < g.bottom_margin - 1e-6 {
                    break;
                }
                row_y_bls.push(y_bl);
            }
            let closed_grid = meta.is_grid && cols.len() >= 2 && row_y_bls.len() >= 2;
            let (x0, x1) = if closed_grid {
                (cols[0], *cols.last().unwrap())
            } else {
                (g.left_margin, project.width_mm - g.right_margin)
            };
            let mut push_guide_seg = |p0_bl: [f64; 2], p1_bl: [f64; 2]| -> Result<()> {
                let a = transform_pt(&tf, p0_bl, project.height_mm, config.origin)?;
                let b = transform_pt(&tf, p1_bl, project.height_mm, config.origin)?;
                if a == b {
                    return Ok(());
                }
                if config.max_segment_mm.is_some() {
                    let (mut pts, _) = subdivide_stroke(
                        vec![a, b],
                        vec![0.0, 0.0],
                        config.max_segment_mm,
                        &mut remaining_pts,
                        cancel,
                    )?;
                    pts.dedup();
                    if pts.len() < 2 {
                        return Ok(());
                    }
                    for &p in &pts {
                        touch_ext(p);
                    }
                    entities.push(DxfEntity::Polyline {
                        layer: GUIDE_LAYER.to_owned(),
                        closed: false,
                        pts,
                    });
                } else {
                    if remaining_pts < 2 {
                        return Err(over_limit("笔路顶点数超过安全上限"));
                    }
                    remaining_pts -= 2;
                    touch_ext(a);
                    touch_ext(b);
                    entities.push(DxfEntity::Line {
                        layer: GUIDE_LAYER.to_owned(),
                        a,
                        b,
                    });
                }
                Ok(())
            };
            if x1 > x0 {
                for &y_bl in &row_y_bls {
                    cancel.check()?;
                    push_guide_seg([x0, y_bl], [x1, y_bl])?;
                }
                if closed_grid {
                    let y_first_bl = row_y_bls[0];
                    let y_last_bl = *row_y_bls.last().unwrap();
                    for &x in &cols {
                        cancel.check()?;
                        push_guide_seg([x, y_first_bl], [x, y_last_bl])?;
                    }
                }
            }
        }
    }

    if !ext_min[0].is_finite() {
        ext_min = lim_min;
        ext_max = lim_max;
    }

    used_layers.sort_by_key(|&(slot, _)| slot);
    let mut layers: Vec<(String, u8)> = Vec::with_capacity(used_layers.len() + 2);
    layers.push(("0".to_owned(), 7));
    if config.include_guides {
        layers.push((GUIDE_LAYER.to_owned(), GUIDE_ACI));
    }
    for (slot, rgb) in used_layers {
        layers.push((pen_layer_name(slot, rgb), rgb_to_aci(rgb)));
    }

    Ok(PreparedDxf {
        layers,
        entities,
        ext_min,
        ext_max,
        lim_min,
        lim_max,
    })
}

pub(super) fn write_dxf(
    project: &Project,
    config: &DxfConfig,
    mut out: impl Write,
    cancel: &Cancellation,
) -> Result<()> {
    let PreparedDxf {
        layers,
        entities,
        ext_min,
        ext_max,
        lim_min,
        lim_max,
    } = prepare_entities(project, config, cancel)?;

    let mut emit = || -> io::Result<()> {
        // HEADER section (strict AutoCAD R12 AC1009; metric mm).
        write_pair(&mut out, 0, "SECTION")?;
        write_pair(&mut out, 2, "HEADER")?;
        write_pair(&mut out, 9, "$ACADVER")?;
        write_pair(&mut out, 1, "AC1009")?;
        write_pair(&mut out, 9, "$INSUNITS")?;
        write_pair(&mut out, 70, "4")?;
        write_pair(&mut out, 9, "$MEASUREMENT")?;
        write_pair(&mut out, 70, "1")?;
        write_pair(&mut out, 9, "$EXTMIN")?;
        write_coord_3d(&mut out, 10, ext_min)?;
        write_pair(&mut out, 9, "$EXTMAX")?;
        write_coord_3d(&mut out, 10, ext_max)?;
        write_pair(&mut out, 9, "$LIMMIN")?;
        write_pair(&mut out, 10, &fmt_mm(lim_min[0]))?;
        write_pair(&mut out, 20, &fmt_mm(lim_min[1]))?;
        write_pair(&mut out, 9, "$LIMMAX")?;
        write_pair(&mut out, 10, &fmt_mm(lim_max[0]))?;
        write_pair(&mut out, 20, &fmt_mm(lim_max[1]))?;
        write_pair(&mut out, 0, "ENDSEC")?;

        // TABLES section (LTYPE CONTINUOUS + LAYER table).
        write_pair(&mut out, 0, "SECTION")?;
        write_pair(&mut out, 2, "TABLES")?;
        write_pair(&mut out, 0, "TABLE")?;
        write_pair(&mut out, 2, "LTYPE")?;
        write_pair(&mut out, 70, "1")?;
        write_pair(&mut out, 0, "LTYPE")?;
        write_pair(&mut out, 2, "CONTINUOUS")?;
        write_pair(&mut out, 70, "0")?;
        write_pair(&mut out, 3, "Solid line")?;
        write_pair(&mut out, 72, "65")?;
        write_pair(&mut out, 73, "0")?;
        write_pair(&mut out, 40, "0.0000")?;
        write_pair(&mut out, 0, "ENDTAB")?;

        write_pair(&mut out, 0, "TABLE")?;
        write_pair(&mut out, 2, "LAYER")?;
        write_pair(&mut out, 70, &layers.len().to_string())?;
        for (name, aci) in &layers {
            write_pair(&mut out, 0, "LAYER")?;
            write_pair(&mut out, 2, name)?;
            write_pair(&mut out, 70, "0")?;
            write_pair(&mut out, 62, &aci.to_string())?;
            write_pair(&mut out, 6, "CONTINUOUS")?;
        }
        write_pair(&mut out, 0, "ENDTAB")?;
        write_pair(&mut out, 0, "ENDSEC")?;

        // BLOCKS section (empty for R12 simplicity).
        write_pair(&mut out, 0, "SECTION")?;
        write_pair(&mut out, 2, "BLOCKS")?;
        write_pair(&mut out, 0, "ENDSEC")?;

        // ENTITIES section (R12 POLYLINE/VERTEX/SEQEND and LINE for unsubdivided guides).
        write_pair(&mut out, 0, "SECTION")?;
        write_pair(&mut out, 2, "ENTITIES")?;
        for entity in &entities {
            match entity {
                DxfEntity::Polyline { layer, closed, pts } => {
                    write_pair(&mut out, 0, "POLYLINE")?;
                    write_pair(&mut out, 8, layer)?;
                    write_pair(&mut out, 66, "1")?;
                    write_coord_3d(&mut out, 10, [0.0, 0.0])?;
                    write_pair(&mut out, 70, if *closed { "1" } else { "0" })?;
                    for &pt in pts {
                        write_pair(&mut out, 0, "VERTEX")?;
                        write_pair(&mut out, 8, layer)?;
                        write_coord_3d(&mut out, 10, pt)?;
                    }
                    write_pair(&mut out, 0, "SEQEND")?;
                    write_pair(&mut out, 8, layer)?;
                }
                DxfEntity::Line { layer, a, b } => {
                    write_pair(&mut out, 0, "LINE")?;
                    write_pair(&mut out, 8, layer)?;
                    write_coord_3d(&mut out, 10, *a)?;
                    write_coord_3d(&mut out, 11, *b)?;
                }
            }
        }
        write_pair(&mut out, 0, "ENDSEC")?;
        write_pair(&mut out, 0, "EOF")
    };

    emit().map_err(|e| match e.kind() {
        io::ErrorKind::FileTooLarge => over_limit(&e.to_string()),
        _ => Error::new("storage_failed", e.to_string()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::writerstudio::{
        Kind, Stroke,
        page::{Guide, PageMeta},
    };
    use std::collections::{BTreeMap, HashMap};

    struct ParsedDxf {
        header: HashMap<String, Vec<(i32, String)>>,
        layers: BTreeMap<String, u8>,
        polylines: Vec<(String, i32, Vec<[f64; 2]>)>,
        lines: Vec<(String, [f64; 2], [f64; 2])>,
    }

    fn parse_strict_r12(text: &str) -> ParsedDxf {
        assert!(!text.contains("-0.0000"), "DXF must never contain -0.0000");
        assert!(!text.contains('\r'), "DXF uses LF line endings");
        let raw_lines: Vec<&str> = text.lines().collect();
        assert_eq!(
            raw_lines.len() % 2,
            0,
            "group-code/value pairs must be even"
        );
        let mut pairs = Vec::with_capacity(raw_lines.len() / 2);
        for chunk in raw_lines.chunks_exact(2) {
            let code: i32 = chunk[0].trim().parse().expect("numeric group code");
            assert_eq!(
                chunk[0].len(),
                3,
                "R12 group codes right-aligned to 3 chars"
            );
            assert!(
                code != 100 && code != 5,
                "strict R12 AC1009 forbids group code {code}"
            );
            pairs.push((code, chunk[1].to_owned()));
        }
        assert_eq!(pairs.last().unwrap(), &(0, "EOF".to_owned()));

        let mut header: HashMap<String, Vec<(i32, String)>> = HashMap::new();
        let mut layers: BTreeMap<String, u8> = BTreeMap::new();
        let mut polylines = Vec::new();
        let mut lines = Vec::new();

        let mut i = 0usize;
        let mut section = String::new();
        while i < pairs.len() - 1 {
            let (code, ref val) = pairs[i];
            if code == 0 && val == "SECTION" {
                assert_eq!(pairs[i + 1].0, 2);
                section = pairs[i + 1].1.clone();
                i += 2;
                continue;
            }
            if code == 0 && val == "ENDSEC" {
                section.clear();
                i += 1;
                continue;
            }
            match section.as_str() {
                "HEADER" => {
                    assert_eq!(code, 9);
                    let var = val.clone();
                    i += 1;
                    let mut vals = Vec::new();
                    while i < pairs.len() && pairs[i].0 != 9 && pairs[i].0 != 0 {
                        vals.push(pairs[i].clone());
                        i += 1;
                    }
                    header.insert(var, vals);
                }
                "TABLES" => {
                    if code == 0 && val == "LAYER" {
                        i += 1;
                        let mut name = String::new();
                        let mut aci = 0u8;
                        while i < pairs.len() && pairs[i].0 != 0 {
                            match pairs[i].0 {
                                2 => name = pairs[i].1.clone(),
                                62 => aci = pairs[i].1.parse().unwrap(),
                                _ => {}
                            }
                            i += 1;
                        }
                        assert!(name.len() <= 31, "R12 layer name > 31 chars: {name}");
                        assert!(
                            name.bytes()
                                .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_'),
                            "layer name must be uppercase [A-Z0-9_]: {name}"
                        );
                        layers.insert(name, aci);
                    } else {
                        i += 1;
                    }
                }
                "ENTITIES" => {
                    if code == 0 && val == "POLYLINE" {
                        i += 1;
                        let mut layer = String::new();
                        let mut flag = 0i32;
                        while i < pairs.len() && pairs[i].0 != 0 {
                            match pairs[i].0 {
                                8 => layer = pairs[i].1.clone(),
                                70 => flag = pairs[i].1.parse().unwrap(),
                                _ => {}
                            }
                            i += 1;
                        }
                        let mut verts = Vec::new();
                        while i < pairs.len() && pairs[i] == (0, "VERTEX".to_owned()) {
                            i += 1;
                            let (mut vx, mut vy) = (0.0_f64, 0.0_f64);
                            while i < pairs.len() && pairs[i].0 != 0 {
                                match pairs[i].0 {
                                    8 => assert_eq!(pairs[i].1, layer),
                                    10 => vx = pairs[i].1.parse().unwrap(),
                                    20 => vy = pairs[i].1.parse().unwrap(),
                                    _ => {}
                                }
                                i += 1;
                            }
                            verts.push([vx, vy]);
                        }
                        assert_eq!(pairs[i], (0, "SEQEND".to_owned()));
                        i += 1;
                        assert_eq!(pairs[i], (8, layer.clone()));
                        i += 1;
                        assert!(verts.len() >= 2, "POLYLINE must contain >= 2 vertices");
                        polylines.push((layer, flag, verts));
                    } else if code == 0 && val == "LINE" {
                        i += 1;
                        let mut layer = String::new();
                        let (mut ax, mut ay, mut bx, mut by) = (0.0, 0.0, 0.0, 0.0);
                        while i < pairs.len() && pairs[i].0 != 0 {
                            match pairs[i].0 {
                                8 => layer = pairs[i].1.clone(),
                                10 => ax = pairs[i].1.parse().unwrap(),
                                20 => ay = pairs[i].1.parse().unwrap(),
                                11 => bx = pairs[i].1.parse().unwrap(),
                                21 => by = pairs[i].1.parse().unwrap(),
                                _ => {}
                            }
                            i += 1;
                        }
                        lines.push((layer, [ax, ay], [bx, by]));
                    } else {
                        panic!("unexpected entity in ENTITIES: {:?}", pairs[i]);
                    }
                }
                _ => i += 1,
            }
        }
        assert_eq!(header["$ACADVER"], vec![(1, "AC1009".to_owned())]);
        assert_eq!(header["$INSUNITS"], vec![(70, "4".to_owned())]);
        assert_eq!(header["$MEASUREMENT"], vec![(70, "1".to_owned())]);
        ParsedDxf {
            header,
            layers,
            polylines,
            lines,
        }
    }

    fn mk_stroke(pts: Vec<[f64; 2]>, color: [u8; 3], closed: bool) -> Stroke {
        Stroke {
            kind: Kind::Native,
            pressure: Vec::new(),
            color,
            is_dot_dab: false,
            pts,
            closed,
            widths: None,
        }
    }

    fn sample_project() -> Project {
        Project {
            width_mm: 148.0,
            height_mm: 210.0,
            strokes: vec![
                mk_stroke(vec![[10.0, 20.0], [40.0, 20.0]], [22, 47, 69], false),
                mk_stroke(
                    vec![[20.0, 50.0], [30.0, 50.0], [30.0, 60.0], [20.0, 60.0]],
                    [220, 38, 38],
                    true,
                ),
                mk_stroke(vec![[50.0, 80.0]], [0, 0, 255], false), // degenerate 1-pt skipped
            ],
            blocks: vec![3],
            page_meta: Some(PageMeta {
                preset_name: Some("A5"),
                guide: Guide {
                    style: "lines",
                    grid_x: 10.0,
                    grid_y: 10.0,
                    line_spacing: 10.0,
                    double_gap: 2.0,
                    top_margin: 20.0,
                    bottom_margin: 180.0,
                    left_margin: 12.0,
                    right_margin: 12.0,
                    baseline_offset: 0.0,
                    line_width: 1.2,
                    color: "",
                    rotation: 0,
                },
                pen_palette: Vec::new(),
                stroke_range: None,
                is_grid: false,
            }),
        }
    }

    #[test]
    fn emits_strict_r12_with_layers_closed_ring_extents_and_zero_neg_zero() {
        let proj = sample_project();
        let mut buf = Vec::new();
        proj.write_dxf(&DxfConfig::default(), &mut buf).unwrap();
        let parsed = parse_strict_r12(&String::from_utf8(buf).unwrap());

        assert!(parsed.layers.contains_key("0"));
        assert!(!parsed.layers.contains_key(GUIDE_LAYER));
        assert!(parsed.layers.contains_key("PEN_1_162F45"));
        assert!(parsed.layers.contains_key("PEN_2_DC2626"));
        assert_eq!(parsed.polylines.len(), 2);
        assert!(parsed.lines.is_empty());

        // Open polyline (`70 = 0`) and closed ring (`70 = 1`, no duplicate closing vertex).
        assert_eq!(parsed.polylines[0].0, "PEN_1_162F45");
        assert_eq!(parsed.polylines[0].1, 0);
        assert_eq!(parsed.polylines[0].2, vec![[10.0, 20.0], [40.0, 20.0]]);

        assert_eq!(parsed.polylines[1].0, "PEN_2_DC2626");
        assert_eq!(parsed.polylines[1].1, 1);
        assert_eq!(parsed.polylines[1].2.len(), 4);

        let ext_min: Vec<f64> = parsed.header["$EXTMIN"]
            .iter()
            .take(2)
            .map(|(_, v)| v.parse().unwrap())
            .collect();
        let ext_max: Vec<f64> = parsed.header["$EXTMAX"]
            .iter()
            .take(2)
            .map(|(_, v)| v.parse().unwrap())
            .collect();
        assert_eq!(ext_min, vec![10.0, 20.0]);
        assert_eq!(ext_max, vec![40.0, 60.0]);
    }

    #[test]
    fn supports_top_left_origin_guides_subdivision_transforms_and_bed_check() {
        let proj = sample_project();

        // TopLeft origin + guides + subdivision.
        let cfg = DxfConfig {
            origin: GcodeOrigin::TopLeft,
            include_guides: true,
            max_segment_mm: Some(5.0),
            ..DxfConfig::default()
        };
        let mut buf = Vec::new();
        proj.write_dxf(&cfg, &mut buf).unwrap();
        let parsed = parse_strict_r12(&String::from_utf8(buf).unwrap());
        assert_eq!(parsed.layers.get(GUIDE_LAYER), Some(&GUIDE_ACI));
        // 2 ink polylines + 1 sheet border + 2 ruling lines (y_tl = 20, 30)
        assert_eq!(parsed.polylines.len(), 5);
        assert!((parsed.polylines[0].2[0][1] - 190.0).abs() < 1e-4);
        assert!(parsed.polylines[0].2.len() >= 7); // 30 mm split into <= 5 mm steps
        // Closed ring closing edge also subdivided (40 mm perimeter / 5 mm = 8 verts).
        assert_eq!(parsed.polylines[1].1, 1);
        assert_eq!(parsed.polylines[1].2.len(), 8);
        for (_, _, pts) in &parsed.polylines {
            for w in pts.windows(2) {
                assert!(dist(w[0], w[1]) <= 5.0 + 1e-3);
            }
        }

        // Unsubdivided guides emit LINE entities.
        let mut g_buf = Vec::new();
        proj.write_dxf(
            &DxfConfig {
                include_guides: true,
                ..DxfConfig::default()
            },
            &mut g_buf,
        )
        .unwrap();
        let g_parsed = parse_strict_r12(&String::from_utf8(g_buf).unwrap());
        assert_eq!(g_parsed.lines.len(), 2);
        assert_eq!(g_parsed.lines[0].0, GUIDE_LAYER);

        // Offset + rotation + tiny negative rounding -> zero `-0.0000`.
        let mut tf_buf = Vec::new();
        proj.write_dxf(
            &DxfConfig {
                offset_mm: [-1e-8, 5.0],
                angle_deg: 90.0,
                ..DxfConfig::default()
            },
            &mut tf_buf,
        )
        .unwrap();
        let tf_parsed = parse_strict_r12(&String::from_utf8(tf_buf).unwrap());
        assert!((tf_parsed.polylines[0].2[0][0] - (-20.0)).abs() < 1e-3);
        assert!((tf_parsed.polylines[0].2[0][1] - 15.0).abs() < 1e-3);

        // Two-point alignment (pure translation +10, +5).
        let mut al_buf = Vec::new();
        proj.write_dxf(
            &DxfConfig {
                two_point_align: Some(TwoPointAlign {
                    paper_a: [10.0, 20.0],
                    paper_b: [40.0, 20.0],
                    machine_a: [20.0, 25.0],
                    machine_b: [50.0, 25.0],
                }),
                ..DxfConfig::default()
            },
            &mut al_buf,
        )
        .unwrap();
        let al_parsed = parse_strict_r12(&String::from_utf8(al_buf).unwrap());
        assert_eq!(al_parsed.polylines[0].2, vec![[20.0, 25.0], [50.0, 25.0]]);

        // Bed overflow rejects before writing any bytes.
        let mut err_buf = Vec::new();
        let err = proj
            .write_dxf(
                &DxfConfig {
                    bed_mm: Some([35.0, 100.0]),
                    ..DxfConfig::default()
                },
                &mut err_buf,
            )
            .unwrap_err();
        assert_eq!(err.code, "writerstudio_size");
        assert!(err_buf.is_empty());
    }

    #[test]
    fn rgb_to_aci_maps_standard_pen_colors_distinctly() {
        assert_eq!(rgb_to_aci([0, 0, 0]), 7);
        assert_eq!(rgb_to_aci([22, 47, 69]), rgb_to_aci([22, 47, 69]));
        let palette = [
            [31, 36, 48],    // black
            [200, 35, 45],   // red
            [29, 95, 167],   // blue
            [30, 130, 76],   // green
            [211, 84, 0],    // orange
            [125, 60, 152],  // purple
            [121, 85, 72],   // brown
            [110, 118, 129], // gray
        ];
        let mapped: Vec<u8> = palette.into_iter().map(rgb_to_aci).collect();
        for (i, &a) in mapped.iter().enumerate() {
            assert!((1..=255).contains(&a));
            for &b in &mapped[i + 1..] {
                assert_ne!(
                    a, b,
                    "standard pen colors should map to distinct ACI indices"
                );
            }
        }
        assert_eq!(rgb_to_aci([255, 0, 0]), 1);
        assert_eq!(rgb_to_aci([0, 255, 0]), 3);
        assert_eq!(rgb_to_aci([0, 0, 255]), 5);
    }

    #[test]
    fn empty_project_falls_back_to_sheet_limits_and_preserves_palette_slots() {
        let empty = Project {
            width_mm: 100.0,
            height_mm: 50.0,
            strokes: Vec::new(),
            blocks: Vec::new(),
            page_meta: None,
        };
        let mut buf = Vec::new();
        empty.write_dxf(&DxfConfig::default(), &mut buf).unwrap();
        let parsed = parse_strict_r12(&String::from_utf8(buf).unwrap());
        assert_eq!(parsed.header["$EXTMIN"][0].1, "0.0000");
        assert_eq!(parsed.header["$EXTMAX"][0].1, "100.0000");
        assert_eq!(parsed.header["$EXTMAX"][1].1, "50.0000");

        let mut sliced = sample_project();
        sliced.strokes = vec![mk_stroke(
            vec![[10.0, 20.0], [20.0, 20.0]],
            [220, 38, 38],
            false,
        )];
        sliced.page_meta.as_mut().unwrap().pen_palette = vec![[22, 47, 69], [220, 38, 38]];
        let mut s_buf = Vec::new();
        sliced.write_dxf(&DxfConfig::default(), &mut s_buf).unwrap();
        let s_parsed = parse_strict_r12(&String::from_utf8(s_buf).unwrap());
        assert!(s_parsed.layers.contains_key("PEN_2_DC2626"));
        assert!(!s_parsed.layers.contains_key("PEN_1_162F45"));
    }

    #[test]
    fn handles_dedup_degenerate_three_vertex_ring_cancellation_and_point_budget() {
        // 1. Consecutive duplicate points collapse; `[A, A, A]` is skipped; 3-vertex `[A, B, A]`
        // becomes a 2-vertex open polyline (`70 = 0`) without a duplicate closing point.
        let proj = Project {
            width_mm: 100.0,
            height_mm: 50.0,
            strokes: vec![
                mk_stroke(
                    vec![[5.0, 5.0], [5.0, 5.0], [20.0, 5.0], [20.0, 5.0]],
                    [0, 0, 0],
                    false,
                ),
                mk_stroke(vec![[7.0, 7.0], [7.0, 7.0], [7.0, 7.0]], [0, 0, 0], false),
                mk_stroke(
                    vec![[0.0, 0.0], [10.0, 0.0], [0.0, 0.0]],
                    [200, 35, 45],
                    true,
                ),
            ],
            blocks: vec![3],
            page_meta: Some(PageMeta {
                preset_name: None,
                guide: Guide {
                    style: "lines",
                    grid_x: 10.0,
                    grid_y: 10.0,
                    line_spacing: 10.0,
                    double_gap: 2.0,
                    top_margin: 10.0,
                    bottom_margin: 10.0,
                    left_margin: 50.0,
                    right_margin: 50.0, // x1 == x0, zero-length ruling lines skipped
                    baseline_offset: 0.0,
                    line_width: 1.2,
                    color: "",
                    rotation: 0,
                },
                pen_palette: Vec::new(),
                stroke_range: None,
                is_grid: false,
            }),
        };
        let mut buf = Vec::new();
        proj.write_dxf(
            &DxfConfig {
                include_guides: true,
                ..DxfConfig::default()
            },
            &mut buf,
        )
        .unwrap();
        let parsed = parse_strict_r12(&String::from_utf8(buf).unwrap());
        assert!(parsed.lines.is_empty(), "zero-length ruling lines skipped");
        assert_eq!(parsed.polylines.len(), 3); // 2 ink + 1 sheet frame
        assert_eq!(parsed.polylines[0].2, vec![[5.0, 5.0], [20.0, 5.0]]);
        assert_eq!(parsed.polylines[1].1, 0, "degenerate ring emitted open");
        assert_eq!(parsed.polylines[1].2, vec![[0.0, 0.0], [10.0, 0.0]]);

        // 2. Invalid project dimensions fail cleanly.
        let mut bad_dim = proj.clone_empty_meta(0.0, 50.0);
        let mut out = Vec::new();
        assert_eq!(
            bad_dim
                .write_dxf(&DxfConfig::default(), &mut out)
                .unwrap_err()
                .code,
            "writerstudio"
        );
        bad_dim.width_mm = f64::NAN;
        assert_eq!(
            bad_dim
                .write_dxf(&DxfConfig::default(), &mut out)
                .unwrap_err()
                .code,
            "writerstudio"
        );

        // 3. Pre-cancelled token aborts before emitting bytes.
        let cancel = Cancellation::default();
        cancel.cancel();
        let err = write_dxf(&proj, &DxfConfig::default(), &mut out, &cancel).unwrap_err();
        assert_eq!(err.code, "cancelled");
        assert!(out.is_empty());

        // 4. Subdivision over MAX_SUBDIVIDED_POINTS fails before huge allocation.
        let huge = Project {
            width_mm: 500_000.0,
            height_mm: 100.0,
            strokes: vec![mk_stroke(
                vec![[0.0, 10.0], [250_000.0, 10.0]],
                [0, 0, 0],
                false,
            )],
            blocks: vec![1],
            page_meta: None,
        };
        let err = huge
            .write_dxf(
                &DxfConfig {
                    max_segment_mm: Some(0.1),
                    ..DxfConfig::default()
                },
                &mut out,
            )
            .unwrap_err();
        assert_eq!(err.code, "writerstudio_limit");
        assert!(out.is_empty());
    }

    impl Project {
        fn clone_empty_meta(&self, width_mm: f64, height_mm: f64) -> Self {
            Self {
                width_mm,
                height_mm,
                strokes: Vec::new(),
                blocks: Vec::new(),
                page_meta: None,
            }
        }
    }
}
