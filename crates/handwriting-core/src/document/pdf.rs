use crate::{Error, Limits, Result};
use hayro::{
    hayro_interpret::{
        BlendMode, ClipPath, Context, Device, DrawMode, DrawProps, Image, ImageDrawProps,
        InterpreterCache, InterpreterSettings, Paint, SoftMask, TransformExt,
        font::{Glyph, GlyphRun},
        hayro_cmap::BfString,
        interpret,
    },
    hayro_syntax::{
        LoadPdfError, Pdf,
        content::UntypedIter,
        object::{Dict, Name, Object, ObjectIdentifier},
        page::Resources,
    },
    kurbo::{BezPath, PathSeg, Rect, Shape},
};
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

struct Letter {
    text: String,
    u: f64,
    v: f64,
    width: f64,
    height: f64,
    angle: i32,
}

struct Line {
    text: String,
    bounds: Rect,
    height: f64,
    angle: i32,
    row: usize,
}

// Keep plausible gutters separate until repeated prose and table rules have
// decided whether they are columns. Ordinary word gaps are rejoined below.
const COLUMN_GAP: f64 = 1.5;

struct Collector {
    letters: Vec<Letter>,
    seen: HashSet<(String, i64, i64, i32)>,
    clips: Vec<Rect>,
    visible: Vec<bool>,
    characters: usize,
    limit: usize,
    horizontal_rules: Vec<Rect>,
    vertical_rules: HashSet<i64>,
    page_area: f64,
    significant_image: bool,
    image_regions: Vec<Rect>,
}

struct ContentBudget {
    bytes: u64,
    max_bytes: u64,
    operations: usize,
    forms: HashMap<ObjectIdentifier, Arc<[u8]>>,
    active: HashSet<ObjectIdentifier>,
}

impl ContentBudget {
    fn add_bytes(&mut self, length: usize) -> Result<()> {
        self.bytes = self.bytes.saturating_add(length as u64);
        if self.bytes > self.max_bytes {
            return Err(Error::new("archive_limit", "PDF 页面内容流过大"));
        }
        Ok(())
    }

    fn check(&mut self, content: &[u8], resources: &Resources<'_>, depth: usize) -> Result<()> {
        if depth > 50 {
            return Err(Error::new("archive_limit", "PDF 表单嵌套过深"));
        }
        let mut operations = UntypedIter::new(content);
        while let Some(operation) = operations.next() {
            self.operations += 1;
            if self.operations > 200_000 {
                return Err(Error::new("archive_limit", "PDF 页面绘图指令过多"));
            }
            if &**operation.operator != b"Do" {
                continue;
            }
            let Some(Object::Name(name)) = operation.operands().last() else {
                continue;
            };
            let Some(form) = resources.get_x_object(name) else {
                continue;
            };
            if form
                .dict()
                .get::<Name<'_>>(b"Subtype")
                .is_none_or(|name| name.as_ref() != b"Form")
            {
                continue;
            }
            let id = form.obj_id();
            if !self.active.insert(id) {
                return Err(Error::new("archive_limit", "PDF 表单存在循环引用"));
            }
            let data = if let Some(data) = self.forms.get(&id) {
                data.clone()
            } else {
                let data = form
                    .decoded_data()
                    .map_err(|_| Error::new("invalid_document", "无法读取 PDF 表单内容流"))?;
                self.add_bytes(data.len())?;
                let data: Arc<[u8]> = Arc::from(data.into_owned());
                self.forms.insert(id, data.clone());
                data
            };
            let own_resources = form
                .dict()
                .get::<Dict<'_>>(b"Resources")
                .map(Resources::new);
            // Count operations at every invocation, but decoded bytes only once.
            // Forms without Resources inherit the caller's resource dictionary.
            self.check(
                &data,
                own_resources.as_ref().unwrap_or(resources),
                depth + 1,
            )?;
            self.active.remove(&id);
        }
        Ok(())
    }
}

pub(super) fn extract(bytes: &[u8], limits: &Limits) -> Result<super::ImportResult> {
    let pdf = Pdf::new(bytes.to_vec()).map_err(|error| match error {
        LoadPdfError::Decryption(_) => Error::new("encrypted_pdf", "PDF 需要解密后再导入"),
        LoadPdfError::Invalid => Error::new("invalid_document", "无法读取 PDF"),
    })?;
    if pdf.pages().len() > limits.max_pages {
        return Err(Error::new("page_limit", "PDF 页数超过限制"));
    }
    let mut result = String::new();
    let mut characters = 0usize;
    let mut partial = false;
    let mut budget = ContentBudget {
        bytes: 0,
        max_bytes: limits.max_archive_bytes,
        operations: 0,
        forms: HashMap::new(),
        active: HashSet::new(),
    };
    let cache = InterpreterCache::new();
    for page in pdf.pages().iter() {
        let content = page.page_stream().unwrap_or_default();
        budget.add_bytes(content.len())?;
        budget.operations = 0;
        budget.check(content, page.resources(), 0)?;
        let (width, height) = page.render_dimensions();
        if !width.is_finite() || !height.is_finite() || width <= 0.0 || height <= 0.0 {
            return Err(Error::new("invalid_document", "PDF 页面尺寸无效"));
        }
        let target = Rect::new(0.0, 0.0, width as f64, height as f64);
        let mut context = Context::new(
            page.initial_transform(true).to_kurbo(),
            target,
            &cache,
            page.xref(),
            InterpreterSettings::default(),
        );
        let mut collector = Collector {
            letters: Vec::new(),
            seen: HashSet::new(),
            clips: vec![target],
            visible: vec![true],
            characters: 0,
            limit: limits.max_text_chars.saturating_sub(characters),
            horizontal_rules: Vec::new(),
            vertical_rules: HashSet::new(),
            page_area: target.area(),
            significant_image: false,
            image_regions: Vec::new(),
        };
        interpret(
            page.typed_operations(),
            page.resources(),
            &mut context,
            &mut collector,
        );
        if collector.characters > collector.limit {
            return Err(Error::new("text_limit", "提取文本过长"));
        }
        partial |= collector.significant_image
            || image_coverage(&collector.image_regions) >= collector.page_area * 0.05;
        let grid_rules = if collector.vertical_rules.len() >= 3 {
            collector.horizontal_rules.as_slice()
        } else {
            &[]
        };
        let text = reading_order(lines(collector.letters), grid_rules, 0);
        if text.is_empty() {
            continue;
        }
        let separator = if result.is_empty() { "" } else { "\n\n" };
        characters = characters.saturating_add(separator.len() + text.chars().count());
        if characters > limits.max_text_chars {
            return Err(Error::new("text_limit", "提取文本过长"));
        }
        result.push_str(separator);
        result.push_str(&text);
    }
    if result.trim().is_empty() {
        return Err(Error::new(
            "no_document_text",
            "PDF 没有可提取的文字，请使用保留版式或填写模式；扫描件需先 OCR",
        ));
    }
    Ok(super::ImportResult {
        text: result,
        warnings: if partial {
            vec!["pdf_partial_text".to_owned()]
        } else {
            vec![]
        },
    })
}

impl Device<'_> for Collector {
    fn draw_glyph_run(&mut self, run: &GlyphRun<'_, '_>, props: DrawProps<'_>, _: &DrawMode) {
        if self.characters > self.limit || self.visible.last() == Some(&false) {
            return;
        }
        if let Paint::Color(color) = &props.paint
            && color.to_rgba().to_rgba8()[3] == 0
        {
            return;
        }
        // Invisible glyphs are intentional: scanned PDFs commonly store OCR text with Tr=3.
        for glyph in run.glyphs() {
            let text = match glyph.as_unicode() {
                Some(BfString::Char(c)) => c.to_string(),
                Some(BfString::String(s)) => s,
                None => continue,
            };
            let text: String = text
                .chars()
                .filter(|c| !c.is_control() && *c != '\u{fffd}')
                .collect();
            if text.is_empty() {
                continue;
            }
            let transform = props.transform * glyph.transform();
            let [a, b, c, d, x, y] = transform.as_coeffs();
            let scale = a.hypot(b);
            let height = c.hypot(d) * 1000.0;
            let advance = match &**glyph {
                Glyph::Outline(g) => g.advance_width(),
                Glyph::Type3(g) => g.advance_width(),
            }
            .unwrap_or(500.0) as f64;
            let width = advance * scale;
            if ![x, y, width, height, scale].iter().all(|n| n.is_finite())
                || height <= 0.0
                || scale <= 0.0
                || width < 0.0
            {
                continue;
            }
            let bounds =
                transform.transform_rect_bbox(Rect::new(0.0, -200.0, advance.max(1.0), 800.0));
            if self
                .clips
                .last()
                .is_some_and(|clip| clip.intersect(bounds).area() <= 0.0)
            {
                continue;
            }
            let angle = (b.atan2(a).to_degrees() * 10.0).round() as i32;
            // Only identical glyphs at the same position are removed; repeated words elsewhere stay.
            if !self.seen.insert((
                text.clone(),
                (x * 10.0).round() as i64,
                (y * 10.0).round() as i64,
                angle,
            )) {
                continue;
            }
            self.characters = self.characters.saturating_add(text.chars().count());
            if self.characters > self.limit {
                return;
            }
            self.letters.push(Letter {
                text,
                u: (x * a + y * b) / scale,
                v: (-x * b + y * a) / scale,
                width,
                height,
                angle,
            });
        }
    }

    fn draw_path(&mut self, path: &BezPath, props: DrawProps<'_>, mode: &DrawMode) {
        if !matches!(mode, DrawMode::Stroke(_) | DrawMode::FillAndStroke(_, _)) {
            return;
        }
        for segment in path.segments() {
            if let PathSeg::Line(line) = segment {
                let p0 = props.transform * line.p0;
                let p1 = props.transform * line.p1;
                if (p0.y - p1.y).abs() < 0.5
                    && (p0.x - p1.x).abs() > 40.0
                    && self.horizontal_rules.len() < 4096
                {
                    self.horizontal_rules.push(Rect::new(
                        p0.x.min(p1.x),
                        p0.y,
                        p0.x.max(p1.x),
                        p0.y,
                    ));
                }
                if (p0.x - p1.x).abs() < 0.5
                    && (p0.y - p1.y).abs() > 40.0
                    && self.vertical_rules.len() < 3
                {
                    self.vertical_rules.insert(p0.x.round() as i64);
                }
            }
        }
    }
    fn draw_image(&mut self, image: Image<'_, '_>, props: ImageDrawProps<'_>) {
        if self.significant_image || self.visible.last() == Some(&false) {
            return;
        }
        // Hayro has already scaled the CTM into image-pixel coordinates.
        // Use metadata dimensions, not the PDF image's original unit square.
        let bounds = props.transform.transform_rect_bbox(Rect::new(
            0.0,
            0.0,
            f64::from(image.width()),
            f64::from(image.height()),
        ));
        let visible = self
            .clips
            .last()
            .map_or(bounds, |clip| clip.intersect(bounds));
        // Text import cannot recover raster-only paragraphs. Flag substantial
        // visible image regions without decoding pixels or warning for small logos.
        // This is a partial-import warning, not a claim that OCR is absent.
        let area = visible.area();
        if area.is_finite() && area > 0.0 {
            self.significant_image = area >= self.page_area * 0.05;
            if self.significant_image {
                self.image_regions.clear();
            } else {
                // The page's drawing-operation budget bounds the number of regions.
                self.image_regions.push(visible);
            }
        }
    }
    fn push_clip_path(&mut self, path: &ClipPath) {
        self.push_clip_rect(&path.path.bounding_box());
    }
    fn push_clip_rect(&mut self, rect: &Rect) {
        self.clips.push(
            self.clips
                .last()
                .map_or(*rect, |clip| clip.intersect(*rect)),
        );
    }
    fn pop_clip(&mut self) {
        if self.clips.len() > 1 {
            self.clips.pop();
        }
    }
    fn push_transparency_group(&mut self, opacity: f32, _: Option<SoftMask<'_>>, _: BlendMode) {
        self.visible
            .push(opacity > 0.0 && self.visible.last() != Some(&false));
    }
    fn pop_transparency_group(&mut self) {
        if self.visible.len() > 1 {
            self.visible.pop();
        }
    }
}

fn image_coverage(regions: &[Rect]) -> f64 {
    if regions.is_empty() {
        return 0.0;
    }
    // Sweep the union of visible rectangles in O(n log n) time and O(n) space.
    // Counting unique area makes both tiled scans and repeated/overlapping logos
    // independent of how many image drawing operations the producer used.
    let mut boundaries: Vec<_> = regions.iter().flat_map(|rect| [rect.y0, rect.y1]).collect();
    boundaries.sort_by(f64::total_cmp);
    boundaries.dedup_by(|a, b| a.total_cmp(b).is_eq());
    let mut events = Vec::with_capacity(regions.len() * 2);
    for rect in regions {
        let start = boundaries
            .binary_search_by(|y| y.total_cmp(&rect.y0))
            .unwrap();
        let end = boundaries
            .binary_search_by(|y| y.total_cmp(&rect.y1))
            .unwrap();
        events.push((rect.x0, start, end, 1));
        events.push((rect.x1, start, end, -1));
    }
    events.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut coverage = ImageCoverage {
        counts: vec![0; boundaries.len() * 4],
        lengths: vec![0.0; boundaries.len() * 4],
        boundaries,
    };
    let mut previous = events[0].0;
    let mut area = 0.0;
    for (x, start, end, delta) in events {
        area += (x - previous) * coverage.lengths[1];
        coverage.update(1, (0, coverage.boundaries.len() - 1), (start, end), delta);
        previous = x;
    }
    area
}

struct ImageCoverage {
    boundaries: Vec<f64>,
    counts: Vec<i32>,
    lengths: Vec<f64>,
}

impl ImageCoverage {
    fn update(&mut self, node: usize, span: (usize, usize), range: (usize, usize), delta: i32) {
        let (left, right) = span;
        let (start, end) = range;
        if start >= right || end <= left {
            return;
        }
        if start <= left && end >= right {
            self.counts[node] += delta;
        } else {
            let middle = (left + right) / 2;
            self.update(node * 2, (left, middle), range, delta);
            self.update(node * 2 + 1, (middle, right), range, delta);
        }
        self.lengths[node] = if self.counts[node] > 0 {
            self.boundaries[right] - self.boundaries[left]
        } else if right - left > 1 {
            self.lengths[node * 2] + self.lengths[node * 2 + 1]
        } else {
            0.0
        };
    }
}

fn lines(mut letters: Vec<Letter>) -> Vec<Line> {
    letters.sort_by(|a, b| {
        a.angle
            .cmp(&b.angle)
            .then(a.v.total_cmp(&b.v))
            .then(a.u.total_cmp(&b.u))
    });
    let mut rows: Vec<Vec<Letter>> = Vec::new();
    for letter in letters {
        if let Some(row) = rows.last_mut()
            && row[0].angle == letter.angle
            && (row[0].v - letter.v).abs() <= row[0].height.min(letter.height) * 0.3
        {
            row.push(letter);
        } else {
            rows.push(vec![letter]);
        }
    }
    for row in &mut rows {
        row.sort_by(|a, b| a.u.total_cmp(&b.u));
    }
    attach_scripts(&mut rows);
    let mut result = Vec::new();
    for (row_index, mut row) in rows.into_iter().enumerate() {
        row.sort_by(|a, b| a.u.total_cmp(&b.u));
        let mut line: Option<Line> = None;
        for letter in row {
            let bounds = Rect::new(
                letter.u,
                letter.v - letter.height * 0.8,
                letter.u + letter.width,
                letter.v + letter.height * 0.2,
            );
            if let Some(current) = line.as_mut()
                && letter.u - current.bounds.x1 <= letter.height * COLUMN_GAP
            {
                let gap = letter.u - current.bounds.x1;
                let adjacent_cjk = current.text.chars().next_back().is_some_and(cjk)
                    && letter.text.chars().next().is_some_and(cjk);
                let separated = current.text.ends_with(char::is_whitespace)
                    || letter.text.starts_with(char::is_whitespace)
                    || adjacent_cjk;
                if gap > letter.height * 0.15 && !separated {
                    current.text.push(' ');
                }
                current.text.push_str(&letter.text);
                current.bounds = current.bounds.union(bounds);
            } else {
                if let Some(current) = line.take() {
                    result.push(current);
                }
                line = Some(Line {
                    text: letter.text,
                    bounds,
                    height: letter.height,
                    angle: letter.angle,
                    row: row_index,
                });
            }
        }
        if let Some(current) = line {
            result.push(current);
        }
    }
    result
}

// Smaller glyphs just above/below the preceding baseline glyph are scripts, not
// separate prose lines. Keep the ordinary row tolerance strict so nearby lines
// and small-print paragraphs do not get merged into one another.
fn attach_scripts(rows: &mut [Vec<Letter>]) {
    let mut removed: Vec<_> = rows.iter().map(|row| vec![false; row.len()]).collect();
    let mut additions: Vec<Vec<Letter>> = (0..rows.len()).map(|_| vec![]).collect();
    for (index, row) in rows.iter().enumerate() {
        let mut start = 0;
        while start < row.len() {
            let first = &row[start];
            let mut end = start + 1;
            while end < row.len()
                && row[end].u - row[end - 1].u - row[end - 1].width <= first.height * 0.5
                && (row[end].height - first.height).abs() <= first.height * 0.15
            {
                end += 1;
            }
            let mut candidate: Option<(usize, &Letter, f64)> = None;
            for (other_index, other) in rows
                .iter()
                .enumerate()
                .take((index + 3).min(rows.len()))
                .skip(index.saturating_sub(2))
            {
                if other_index == index || other[0].angle != first.angle {
                    continue;
                }
                let before = other.partition_point(|letter| letter.u <= first.u);
                for base in &other[before.saturating_sub(3)..before] {
                    let gap = first.u - base.u - base.width;
                    let offset = (first.v - base.v).abs();
                    if first.height < base.height * 0.35
                        || first.height > base.height * 0.86
                        || offset < base.height * 0.2
                        || offset > base.height * 0.85
                        || gap < -base.height * 0.2
                        || gap > base.height * 0.55
                        || base.text.trim().is_empty()
                    {
                        continue;
                    }
                    let distance = gap.abs() + offset * 0.1;
                    if candidate
                        .as_ref()
                        .is_none_or(|(_, _, best)| distance < *best)
                    {
                        candidate = Some((other_index, base, distance));
                    }
                }
            }
            if let Some((target, base, _)) = candidate {
                let value: String = row[start..end]
                    .iter()
                    .map(|letter| letter.text.as_str())
                    .collect();
                let symbol = if first.v < base.v { '^' } else { '_' };
                let last = &row[end - 1];
                additions[target].push(Letter {
                    text: format!("{symbol}{{{value}}}"),
                    u: base.u + base.width,
                    v: base.v,
                    width: (last.u + last.width - base.u - base.width).max(0.0),
                    height: base.height,
                    angle: base.angle,
                });
                removed[index][start..end].fill(true);
            }
            start = end;
        }
    }
    for ((row, removed), mut additions) in rows.iter_mut().zip(removed).zip(additions) {
        let mut index = 0;
        row.retain(|_| {
            let keep = !removed[index];
            index += 1;
            keep
        });
        row.append(&mut additions);
    }
}

fn cjk(character: char) -> bool {
    matches!(character, '\u{2e80}'..='\u{9fff}' | '\u{ac00}'..='\u{d7af}' | '\u{f900}'..='\u{faff}' | '\u{20000}'..='\u{323af}')
}

fn substantial(text: &str) -> bool {
    // CJK glyphs occupy roughly twice a Latin character's width; whitespace in a
    // numeric table row must not make that row look like a prose column.
    text.chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| if cjk(c) { 2 } else { 1 })
        .sum::<usize>()
        >= 12
}

fn reading_order(mut lines: Vec<Line>, grid_rules: &[Rect], depth: usize) -> String {
    lines.retain(|line| !line.text.trim().is_empty());
    if lines.is_empty() {
        return String::new();
    }
    let detect_columns = depth < 16;
    lines.sort_by(|a, b| {
        a.angle
            .cmp(&b.angle)
            // Glyph tops vary with font size. The baseline grouping from lines()
            // preserves each row's left-to-right order across candidate gutters.
            .then(a.row.cmp(&b.row))
            .then(a.bounds.x0.total_cmp(&b.bounds.x0))
    });
    // Separate a full-width heading/footer only when the body has repeated paired
    // prose rows. A title must not close the empty gutter of an otherwise clear layout.
    if detect_columns && lines.iter().all(|line| line.angle == lines[0].angle) {
        let paired: Vec<_> = lines
            .windows(2)
            .enumerate()
            .filter_map(|(index, pair)| {
                let [left, right] = pair else { return None };
                (left.row == right.row
                    && right.bounds.x0 - left.bounds.x1
                        > left.height.max(right.height) * COLUMN_GAP
                    && substantial(&left.text)
                    && substantial(&right.text))
                .then_some(index)
            })
            .collect();
        // A section heading can span the gutter between two column blocks.
        // Split at that heading before asking for a gutter across the whole page.
        // Both neighboring blocks must independently pass the existing column
        // and ruled-table checks; isolated paired options are not enough.
        let mut heading_candidates = 0;
        for (position, pair) in paired.windows(2).enumerate() {
            if position < 2 || position + 3 >= paired.len() {
                continue;
            }
            let start = pair[0] + 2;
            let end = pair[1];
            if start >= end {
                continue;
            }
            let gutter_left = lines[pair[0]].bounds.x1.max(lines[pair[1]].bounds.x1);
            let gutter_right = lines[pair[0] + 1]
                .bounds
                .x0
                .min(lines[pair[1] + 1].bounds.x0);
            let split = (gutter_left + gutter_right) * 0.5;
            if gutter_left >= gutter_right
                || !lines[start..end]
                    .iter()
                    .any(|line| line.bounds.x0 < split && line.bounds.x1 > split)
            {
                continue;
            }
            // Keep repeated ambiguous blocks from causing unbounded rescans.
            heading_candidates += 1;
            if heading_candidates > 16 {
                break;
            }
            if column_split(&lines[paired[0]..start], grid_rules).is_none()
                || column_split(&lines[end..paired[position + 3] + 2], grid_rules).is_none()
            {
                continue;
            }
            let after = lines.split_off(end);
            let heading = lines.split_off(start);
            return [
                reading_order(lines, grid_rules, depth + 1),
                reading_order(heading, grid_rules, depth + 1),
                reading_order(after, grid_rules, depth + 1),
            ]
            .into_iter()
            .filter(|text| !text.is_empty())
            .collect::<Vec<_>>()
            .join("\n\n");
        }
        if paired.len() >= 3 {
            let start = paired[0];
            let end = paired[paired.len() - 1] + 2;
            if (start > 0 || end < lines.len())
                && column_split(&lines[start..end], grid_rules).is_some()
            {
                let footer = lines.split_off(end);
                let body = lines.split_off(start);
                return [
                    reading_order(lines, grid_rules, depth + 1),
                    reading_order(body, grid_rules, depth + 1),
                    reading_order(footer, grid_rules, depth + 1),
                ]
                .into_iter()
                .filter(|text| !text.is_empty())
                .collect::<Vec<_>>()
                .join("\n\n");
            }
        }
    }
    if detect_columns && let Some(split) = column_split(&lines, grid_rules) {
        let (left, right): (Vec<_>, Vec<_>) =
            lines.into_iter().partition(|line| line.bounds.x0 < split);
        return format!(
            "{}\n\n{}",
            reading_order(left, grid_rules, depth + 1),
            reading_order(right, grid_rules, depth + 1)
        );
    }
    let mut text = String::new();
    for (index, line) in lines.iter().enumerate() {
        if index > 0 {
            let previous = &lines[index - 1];
            // A gap considered as a possible gutter may still be ordinary
            // spacing when there is insufficient evidence for prose columns.
            let same_row = previous.row == line.row
                && line.bounds.x0 - previous.bounds.x1 <= line.height * 2.5;
            if !same_row {
                text.push('\n');
            } else if !(text.chars().next_back().is_some_and(cjk)
                && line.text.trim().chars().next().is_some_and(cjk))
            {
                text.push(' ');
            }
        }
        text.push_str(line.text.trim());
    }
    text
}

fn column_split(lines: &[Line], grid_rules: &[Rect]) -> Option<f64> {
    // An empty gutter and several substantial lines on each side distinguish prose
    // columns from most short table cells. Ambiguous layouts retain row order.
    if lines.iter().all(|line| line.angle == lines[0].angle) && lines.len() >= 6 {
        let mut intervals: Vec<_> = lines
            .iter()
            .map(|line| {
                (
                    line.bounds.x0,
                    line.bounds.x1,
                    usize::from(substantial(&line.text)),
                )
            })
            .collect();
        intervals.sort_by(|a, b| a.0.total_cmp(&b.0));
        let height = lines.iter().map(|line| line.height).fold(0.0, f64::max);
        let top = lines
            .iter()
            .map(|l| l.bounds.y0)
            .fold(f64::INFINITY, f64::min);
        let bottom = lines
            .iter()
            .map(|l| l.bounds.y1)
            .fold(f64::NEG_INFINITY, f64::max);
        let mut right = intervals[0].1;
        let total: usize = intervals.iter().map(|interval| interval.2).sum();
        let mut before = intervals[0].2;
        for &(left, end, substantial) in &intervals[1..] {
            if left - right > height * COLUMN_GAP && before >= 3 && total - before >= 3 {
                let split = (left + right) * 0.5;
                // A ruled table blocks only a gutter that crosses that table. A
                // small table in the right column must not disable the whole page.
                let crossing: HashSet<_> = grid_rules
                    .iter()
                    .filter(|rule| {
                        rule.x0 < split
                            && rule.x1 > split
                            && rule.y0 >= top - height * 2.0
                            && rule.y0 <= bottom + height * 2.0
                    })
                    .map(|rule| rule.y0.round() as i64)
                    .collect();
                if crossing.len() < 3 {
                    return Some(split);
                }
                // The first plausible gutter belongs to a table: stay in row
                // order rather than repeatedly scanning grid rules on long pages.
                return None;
            }
            right = right.max(end);
            before += substantial;
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn image_coverage_accepts_both_signed_zero_boundaries() {
        assert_eq!(
            image_coverage(&[
                Rect::new(0.0, -0.0, 10.0, 10.0),
                Rect::new(0.0, 0.0, 10.0, 10.0),
            ]),
            100.0
        );
    }
}
