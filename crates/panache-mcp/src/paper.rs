pub mod focus;

use crate::{Guide, PaperMode, PaperScene};
use anyhow::{Context, Result, ensure};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use handwriting_core::photo::PaperProjection;
use handwriting_core::{Limits, Parameters, imaging};
use image::{GenericImageView, Pixel, Rgba};
use serde::{Deserialize, Serialize};
use std::{fs::File, io::Read, path::Path};

#[derive(Clone, Copy, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SceneSource {
    Requested,
    TransparentOutput,
    MeasuredFlatPaper,
    ConservativeFallback,
    #[default]
    Legacy,
}

#[derive(Serialize, Deserialize)]
pub struct PaperLayout {
    #[serde(default)]
    pub scene: PaperScene,
    #[serde(default)]
    pub scene_source: SceneSource,
    pub width: u32,
    pub height: u32,
    pub ruled: bool,
    pub line_spacing: f32,
    pub left: u32,
    pub right: u32,
    pub top: u32,
    pub bottom: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub projection: Option<PaperProjection>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub guided: bool,
    // Missing on saved layouts whose paragraph insets and baseline placements must replay.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub guided_rows: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub photo_size: Option<[u32; 2]>,
}

impl Guide {
    fn points(&self) -> impl Iterator<Item = [u32; 2]> + '_ {
        std::iter::once(self.left)
            .chain(self.via.iter().copied())
            .chain(std::iter::once(self.right))
    }

    fn height_at(&self, x: f32) -> f32 {
        let i = self.via.partition_point(|p| (p[0] as f32) < x);
        let [ax, ay] = if i == 0 { self.left } else { self.via[i - 1] };
        let [bx, by] = self.via.get(i).copied().unwrap_or(self.right);
        ay as f32 + (by as f32 - ay as f32) * (x - ax as f32) / (bx - ax) as f32
    }

    fn ruling(&self, next: &Guide, t: f32, columns: &[f32; 9]) -> handwriting_core::photo::Ruling {
        let mix = |a: f32, b: f32| a + (b - a) * t;
        let height = |x| mix(self.height_at(x), next.height_at(x));
        // Between measured rows the slope may change at a vertex of either guide.
        let curve = if self.via.is_empty() && next.via.is_empty() {
            Vec::new()
        } else {
            let mut xs: Vec<_> = self.points().chain(next.points()).map(|p| p[0]).collect();
            xs.sort_unstable();
            xs.dedup();
            xs.into_iter()
                .map(|x| [x as f32, height(x as f32)])
                .collect()
        };
        handwriting_core::photo::Ruling {
            edges: [
                mix(self.left[0] as f32, next.left[0] as f32),
                mix(self.right[0] as f32, next.right[0] as f32),
            ],
            heights: columns.map(height),
            curve,
        }
    }
}

impl PaperLayout {
    pub fn summary(&self) -> serde_json::Value {
        let mut data = serde_json::json!({"scene":self.scene,"scene_source":self.scene_source,"width":self.width,"height":self.height,"ruled":self.ruled,"line_spacing":self.line_spacing,"left":self.left,"right":self.right,"top":self.top,"bottom":self.bottom});
        if let Some(map) = &self.projection {
            data["alignment"] = serde_json::json!(if self.guided {
                "manual_guides"
            } else {
                map.kind()
            });
            data["photo_size"] = serde_json::json!(self.photo_size);
        } else if !self.ruled {
            data["alignment"] = serde_json::json!(if self.scene == PaperScene::Artwork {
                "original_canvas"
            } else {
                "unverified"
            });
        } else {
            data["alignment"] = serde_json::json!("stored_canvas");
        }
        data
    }
    fn canvas(width: u32, height: u32, font_size: u8) -> Self {
        Self {
            scene: PaperScene::Photographed,
            scene_source: SceneSource::ConservativeFallback,
            guided: false,
            guided_rows: false,
            projection: None,
            photo_size: None,
            width,
            height,
            ruled: false,
            line_spacing: (f32::from(font_size) * 1.65).round(),
            left: width / 12,
            right: width / 12,
            top: height / 18,
            bottom: height / 18,
        }
    }
    pub fn from_guides(width: u32, height: u32, guides: &[Guide]) -> Result<Self> {
        ensure!(
            (2..=32).contains(&guides.len()) && guides[0].row == 0,
            "Supply 2..32 guides starting at row 0"
        );
        for g in guides {
            ensure!(
                g.row <= 512
                    && g.via.len() <= 7
                    && g.points().all(|[x, y]| x < width && y < height)
                    && g.points().zip(g.points().skip(1)).all(|(a, b)| a[0] < b[0]),
                "Invalid guide coordinates or row number: use left, up to seven via points, and right in strictly increasing x order within the photo"
            );
        }
        let columns = std::array::from_fn(|i| i as f32 * (width - 1) as f32 / 8.);
        let center = width as f32 / 2.;
        let last = guides.last().unwrap();
        let first_y = guides[0].height_at(center);
        let last_y = last.height_at(center);
        let step = (last_y - first_y) / f32::from(last.row);
        ensure!(
            step.is_finite() && step >= 1. && last_y < height as f32,
            "Supply ordered baseline rows at least one pixel apart, ending within the image"
        );
        ensure!(
            first_y >= step,
            "Row 0 has {first_y:.1}px above it at image center; it needs one row interval ({step:.1}px). On a tight crop use the next visible ruling as row 0 and renumber the remaining guides."
        );
        let left = guides[0].left[0];
        let right = guides[0].right[0];
        let mut rows = Vec::new();
        for pair in guides.windows(2) {
            let (a, b) = (&pair[0], &pair[1]);
            ensure!(
                b.row > a.row
                    && [0, width - 1]
                        .into_iter()
                        .chain(a.points().chain(b.points()).map(|p| p[0]))
                        .all(|x| b.height_at(x as f32) > a.height_at(x as f32)),
                "Guides must be ordered and may not cross within the image"
            );
            let wa = (a.right[0] - a.left[0]) as f32;
            let wb = (b.right[0] - b.left[0]) as f32;
            for idx in a.row..b.row {
                let t = f32::from(idx - a.row) / f32::from(b.row - a.row);
                // Equal distances on a plane divide a receding pair of edges projectively.
                let t = t * wa / ((1. - t) * wb + t * wa);
                rows.push(a.ruling(b, t, &columns));
            }
        }
        rows.push(last.ruling(last, 0., &columns));
        Ok(Self {
            scene: PaperScene::Photographed,
            scene_source: SceneSource::Requested,
            width,
            height,
            ruled: true,
            line_spacing: step,
            left,
            right: width - right,
            top: (first_y - step).round() as u32,
            bottom: (height as f32 - last_y - step * 0.25).max(0.).round() as u32,
            projection: Some(PaperProjection::Rulings {
                first: first_y,
                step,
                layout_edges: [left as f32, right as f32],
                columns,
                rows,
            }),
            guided: true,
            guided_rows: true,
            photo_size: Some([width, height]),
        })
    }
    pub fn apply(&self, params: &mut Parameters) {
        params.width = None;
        params.height = None;
        params.background_ruled = self.ruled;
        params.guided_rows = self.guided_rows;
        params.line_spacing = self.line_spacing;
        if self.ruled && params.font_size >= self.line_spacing {
            params.font_size = self.ruled_font_size();
        }
        params.left_margin = self.left as f32;
        params.right_margin = self.right as f32;
        params.top_margin = self.top as f32;
        params.bottom_margin = self.bottom as f32;
    }

    pub fn ruled_font_size(&self) -> f32 {
        (self.line_spacing * 0.72).round().max(1.)
    }
}

pub struct ImportedPaper {
    pub layout: PaperLayout,
    pub focus: Option<focus::Profile>,
    pub bytes: Vec<u8>,
}

impl ImportedPaper {
    pub fn read(
        path: &Path,
        font_size: u8,
        mode: PaperMode,
        guides: Option<&[Guide]>,
        scene: Option<PaperScene>,
    ) -> Result<Self> {
        ensure!(
            path.is_absolute() && path.is_file(),
            "paper_path must be an absolute path to an image file readable on the computer running Panache. A chat attachment or URL alone is not a file path. If the client cannot transfer the photo to that computer, explain this instead of guessing a path."
        );
        let limits = Limits::default();
        let file = File::open(path).context("Cannot open paper image")?;
        ensure!(
            file.metadata()?.len() <= limits.max_file_bytes as u64,
            "Paper image exceeds the file size limit"
        );
        let mut bytes = Vec::new();
        file.take(limits.max_file_bytes as u64 + 1)
            .read_to_end(&mut bytes)?;
        let image = imaging::decode(&bytes, &limits)?;
        let mut corrected_background = false;
        let mut regular_spacing = false;
        let mut layout = if let Some(guides) = guides {
            ensure!(mode == PaperMode::Photo, "paper_guides require photo mode");
            PaperLayout::from_guides(image.width(), image.height(), guides)?
        } else if scene == Some(PaperScene::Artwork) && mode == PaperMode::Photo {
            PaperLayout::canvas(image.width(), image.height(), font_size)
        } else {
            let detected = match mode {
                PaperMode::Photo => imaging::identify_photo(&image),
                PaperMode::Flatten => imaging::identify_paper(&image, &bytes),
            };
            match detected {
                Ok(mut lines) => {
                    regular_spacing = lines.confidence >= 0.9 && lines.projection.is_none();
                    if mode == PaperMode::Flatten {
                        if let Some(corrected) = lines.corrected_background.take() {
                            bytes = STANDARD.decode(corrected)?;
                            corrected_background = true;
                            ensure!(
                                bytes.len() <= limits.max_file_bytes,
                                "Aligned paper exceeds the file size limit"
                            );
                        }
                        lines.projection = None;
                    }
                    PaperLayout {
                        scene: PaperScene::Photographed,
                        scene_source: SceneSource::ConservativeFallback,
                        photo_size: lines
                            .projection
                            .as_ref()
                            .map(|_| [image.width(), image.height()]),
                        guided: false,
                        guided_rows: false,
                        projection: lines.projection,
                        width: lines.image_width,
                        height: lines.image_height,
                        ruled: true,
                        line_spacing: lines.line_spacing as f32,
                        left: lines.margin_left,
                        right: lines.margin_right,
                        top: lines.layout_top_margin,
                        bottom: lines.layout_bottom_margin,
                    }
                }
                Err(err) if err.code == "identification_unreliable" => {
                    PaperLayout::canvas(image.width(), image.height(), font_size)
                }
                Err(err) => return Err(err.into()),
            }
        };
        let mut params = Parameters {
            font_size: f32::from(font_size),
            ..Default::default()
        };
        layout.apply(&mut params);
        params.validate(layout.width, layout.height, &limits)?;
        let focus = match scene {
            Some(PaperScene::Artwork | PaperScene::CleanNotes) => None,
            _ if corrected_background => Some(focus::measure(&imaging::decode(&bytes, &limits)?)),
            _ => Some(focus::measure(&image)),
        };
        layout.scene = scene.unwrap_or_else(|| {
            if regular_spacing
                && !corrected_background
                && focus.as_ref().is_some_and(|p| p.sharp_across_sheet())
                && even_paper_color(&image)
            {
                PaperScene::CleanNotes
            } else {
                PaperScene::Photographed
            }
        });
        layout.scene_source = match (scene, layout.scene) {
            (Some(_), _) => SceneSource::Requested,
            (None, PaperScene::CleanNotes) => SceneSource::MeasuredFlatPaper,
            _ => SceneSource::ConservativeFallback,
        };
        if (layout.scene == PaperScene::CleanNotes && layout.ruled)
            || (layout.scene == PaperScene::Photographed
                && regular_spacing
                && !corrected_background)
        {
            // The detected note grid also supplies a real baseline for each row.
            // Align visible strokes within the cell just as for measured guides.
            layout.guided_rows = true;
        }
        Ok(Self {
            layout,
            bytes,
            focus,
        })
    }
}

// Compare the dominant substrate color in 16 cells. Median samples ignore thin rulings;
// using each RGB channel also catches a color cast with little change in luminance.
fn even_paper_color(image: &impl GenericImageView<Pixel = Rgba<u8>>) -> bool {
    let mut low = [255_u8; 3];
    let mut high = [0_u8; 3];
    for row in 0..4 {
        for col in 0..4 {
            let mut channels = [[0; 49]; 3];
            for i in 0..49 {
                let x = ((col * 7 + i % 7) * 2 + 1) as u32 * image.width() / 56;
                let y = ((row * 7 + i / 7) * 2 + 1) as u32 * image.height() / 56;
                let mut color = Rgba([255; 4]);
                color.blend(&image.get_pixel(x, y));
                for (values, &value) in channels.iter_mut().zip(&color.0) {
                    values[i] = value;
                }
            }
            for (c, values) in channels.iter_mut().enumerate() {
                let median = *values.select_nth_unstable(24).1;
                low[c] = low[c].min(median);
                high[c] = high[c].max(median);
            }
        }
    }
    (0..3).all(|c| high[c] - low[c] <= 12)
}

#[cfg(test)]
mod guide_tests {
    use super::*;
    use serde_json::json;

    fn guide(row: u16, y: u32, via: Vec<[u32; 2]>) -> Guide {
        Guide {
            row,
            left: [0, y],
            right: [400, y],
            via,
        }
    }

    #[test]
    fn measured_bend_is_preserved_across_interpolated_rows_and_storage() {
        let guides = [
            guide(0, 90, vec![[200, 104]]),
            guide(2, 170, vec![[200, 180]]),
        ];
        let layout = PaperLayout::from_guides(401, 240, &guides).unwrap();
        let replay: PaperLayout =
            serde_json::from_value(serde_json::to_value(layout).unwrap()).unwrap();
        let projection = replay.projection.unwrap();
        let PaperProjection::Rulings { first, step, .. } = projection else {
            panic!("expected row projection")
        };
        for (row, center_y) in [104., 142., 180.].into_iter().enumerate() {
            let paper_y = first + step * row as f32;
            assert_eq!(projection.photo_point(200., paper_y), [200., center_y]);
            assert_eq!(
                projection.photo_point(0., paper_y),
                [0., 90. + 40. * row as f32]
            );
        }
        let legacy: Guide =
            serde_json::from_value(json!({"row":0,"left":[10,50],"right":[390,60]})).unwrap();
        assert!(legacy.via.is_empty());
        assert_eq!(legacy.height_at(200.), 55.);
    }

    #[test]
    fn off_grid_vertices_survive_storage_row_interpolation_and_rasterization() {
        let guides = [
            guide(0, 100, vec![[150, 100], [175, 120], [200, 100]]),
            guide(2, 160, vec![[205, 160], [232, 180], [245, 160]]),
        ];
        let layout = PaperLayout::from_guides(401, 240, &guides).unwrap();
        let stored = serde_json::to_value(&layout).unwrap();
        let replay: PaperLayout = serde_json::from_value(stored.clone()).unwrap();
        let projection = replay.projection.unwrap();
        let mut ink = image::RgbaImage::new(401, 240);
        let mark = image::Rgba([20, 30, 40, 255]);
        let points = [
            (175, 100, 120),
            (175, 130, 140),
            (232, 130, 140),
            (232, 160, 180),
        ];
        for (x, paper_y, photo_y) in points {
            let paper = [x as f32, paper_y as f32];
            let photo = [x as f32, photo_y as f32];
            assert_eq!(projection.photo_point(paper[0], paper[1]), photo);
            assert_eq!(projection.paper_point(photo), paper);
            ink[(x, paper_y)] = mark;
        }
        let background = image::RgbaImage::new(401, 240);
        let rendered = projection
            .composite(&background, &ink, &Default::default())
            .unwrap();
        for (x, _, photo_y) in points {
            assert_eq!(rendered[(x, photo_y)], mark);
        }
        // A previously stored nine-column layout still replays its sampled profile.
        let mut old = stored;
        for row in old["projection"]["Rulings"]["rows"].as_array_mut().unwrap() {
            row.as_object_mut().unwrap().remove("curve");
        }
        let old: PaperLayout = serde_json::from_value(old).unwrap();
        assert_eq!(
            old.projection.unwrap().photo_point(175., 100.),
            [175., 100.]
        );
    }

    #[test]
    fn stored_manual_guides_replay_the_original_writing_area_policy() {
        let layout =
            PaperLayout::from_guides(401, 240, &[guide(0, 90, vec![]), guide(1, 130, vec![])])
                .unwrap();
        let mut stored = serde_json::to_value(layout).unwrap();
        for applies in [true, false] {
            if !applies {
                stored.as_object_mut().unwrap().remove("guided_rows");
            }
            let restored: PaperLayout = serde_json::from_value(stored.clone()).unwrap();
            let mut params = Parameters::default();
            restored.apply(&mut params);
            assert!(restored.guided);
            assert_eq!(params.guided_rows, applies);
        }
    }

    #[test]
    fn color_sampling_separates_shaded_and_uniform_flat_rulings() {
        for (shaded, expected) in [(false, true), (true, false)] {
            let sheet = image::RgbaImage::from_fn(480, 480, |x, y| {
                let value = if y % 32 < 2 { 135 } else { 236 };
                let tint = if shaded { (x / 8) as u8 } else { 0 };
                Rgba([value, value - tint, value, 255])
            });
            assert_eq!(even_paper_color(&sheet), expected);
        }
    }

    #[test]
    fn stored_layouts_without_scene_keep_the_photo_workflow() {
        let layout: PaperLayout = serde_json::from_value(json!({
            "width":400,"height":240,"ruled":true,"line_spacing":32,
            "left":24,"right":24,"top":32,"bottom":24
        }))
        .unwrap();
        assert_eq!(layout.scene, PaperScene::Photographed);
        assert_eq!(layout.summary()["scene_source"], "legacy");
    }

    #[test]
    fn bad_interior_measurements_are_rejected_before_projecting() {
        for via in [
            vec![[210, 90], [200, 94]],
            vec![[0, 90]],
            vec![[200, 301]],
            vec![[150, 180]],
        ] {
            assert!(
                PaperLayout::from_guides(401, 300, &[guide(0, 100, via), guide(1, 150, vec![])])
                    .is_err()
            );
        }
    }
}
