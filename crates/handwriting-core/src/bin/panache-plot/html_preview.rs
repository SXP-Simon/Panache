//! Zero-dependency offline interactive HTML5 Canvas stroke-playback preview for `panache-plot`.
//!
//! Embeds the exact `panache-plotter` v1 trajectory JSON alongside machine kinematics
//! and page metadata inside a single self-contained HTML document with a strict offline
//! Content Security Policy (zero external URLs, CDNs, or network requests).

use crate::Cli;
use handwriting_core::{
    Cancellation,
    writerstudio::{self, CalibrationSpec, GcodeConfig},
};
use serde_json::{Value, json};
use std::io::Write;

const MAX_HTML_PAYLOAD_BYTES: usize = 64 * 1024 * 1024;

fn round4(v: f64) -> f64 {
    (v * 10_000.0).round() / 10_000.0
}

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

/// Escapes characters that could break out of an HTML `<script type="application/json">`
/// block or confuse legacy JS line terminators while preserving exact JSON semantics.
pub(crate) fn escape_json_for_script(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len() + 32);
    for ch in raw.chars() {
        match ch {
            '<' => out.push_str("\\u003c"),
            '>' => out.push_str("\\u003e"),
            '&' => out.push_str("\\u0026"),
            '\u{2028}' => out.push_str("\\u2028"),
            '\u{2029}' => out.push_str("\\u2029"),
            _ => out.push(ch),
        }
    }
    out
}

fn profile_implies_color_grouping(profile: Option<&str>) -> bool {
    matches!(
        profile,
        Some(
            "writerstudio-z"
                | "eleksdraw-servo"
                | "idraw-grbl"
                | "corexy-marlin"
                | "klipper-pen"
                | "hp7475a"
        )
    )
}

fn build_embedded_payload(
    cli: &Cli,
    book: &writerstudio::Book,
    gcode_cfg: &GcodeConfig,
    cal_spec: Option<CalibrationSpec>,
    cancel: &Cancellation,
) -> Result<Value, (u8, String)> {
    let mut json_buf = Vec::new();
    book.write_plotter_json_with_max_segment(cli.max_segment_mm, &mut json_buf, cancel)
        .map_err(|e| (1, e.to_string()))?;
    let plotter_doc: Value = serde_json::from_slice(&json_buf).map_err(|e| (1, e.to_string()))?;
    let pause_on_color =
        cli.pause_on_color || (cli.resolved_profile == Some("hp7475a") && !cli.no_pen_carousel);
    let eff_cfg = crate::effective_html_gcode_cfg(cli, gcode_cfg);
    let pages_meta: Vec<Value> = book
        .pages()
        .iter()
        .enumerate()
        .map(|(idx, p)| {
            let [pen_down_mm, air_travel_mm] = p.effective_travel_mm(&eff_cfg);
            let est_s = p.estimate_duration_seconds(&eff_cfg);
            let mut obj = json!({
                "page_number": cli.page.unwrap_or(idx + 1),
                "estimated_seconds": round1(est_s),
                "pen_down_mm": round4(pen_down_mm),
                "air_travel_mm": round4(air_travel_mm),
            });
            if let Some(sr) = p.stroke_range() {
                obj["stroke_range"] = serde_json::to_value(sr).expect("serializable");
            }
            obj
        })
        .collect();
    let travel_feed = gcode_cfg
        .travel_feed_mm_min
        .unwrap_or(gcode_cfg.draw_feed_mm_min * 2.0);
    let mut viewer = json!({
        "profile": cli.resolved_profile,
        "profile_implies_color_grouping": profile_implies_color_grouping(cli.resolved_profile),
        "bed_mm": cli.bed_mm,
        "selected_page": cli.page,
        "pause_on_color": pause_on_color,
        "kinematics": {
            "draw_feed_mm_min": round1(gcode_cfg.draw_feed_mm_min),
            "travel_feed_mm_min": round1(travel_feed),
            "accel_mm_s2": round1(gcode_cfg.accel_mm_s2),
        },
        "pages_meta": pages_meta,
    });
    if let Some(spec) = cal_spec {
        let (fa, fb) = spec.fiducials_top_left_mm();
        viewer["fiducials_top_left_mm"] = json!({ "a": fa, "b": fb });
    }
    Ok(json!({
        "plotter": plotter_doc,
        "viewer": viewer,
    }))
}

pub(crate) fn write_html_preview(
    cli: &Cli,
    book: &writerstudio::Book,
    gcode_cfg: &GcodeConfig,
    cal_spec: Option<CalibrationSpec>,
    out: &mut impl Write,
    cancel: &Cancellation,
) -> Result<(), (u8, String)> {
    let payload = build_embedded_payload(cli, book, gcode_cfg, cal_spec, cancel)?;
    let raw_json = serde_json::to_string(&payload).map_err(|e| (1, e.to_string()))?;
    if raw_json.len() > MAX_HTML_PAYLOAD_BYTES {
        return Err((
            1,
            "HTML 预览内嵌轨迹数据超出安全上限，请使用 --page 分页或增大 --max-segment-mm"
                .to_owned(),
        ));
    }
    let safe_json = escape_json_for_script(&raw_json);
    let mut html = String::with_capacity(HTML_HEAD.len() + safe_json.len() + HTML_TAIL.len());
    html.push_str(HTML_HEAD);
    html.push_str(&safe_json);
    html.push_str(HTML_TAIL);
    out.write_all(html.as_bytes())
        .map_err(|e| (1, format!("写入 HTML 预览失败: {e}")))
}

const HTML_HEAD: &str = r#"<!doctype html>
<html lang="zh-CN">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; img-src data:;">
<title>Panache 写字机离线笔路回放</title>
<style>
  :root {
    --bg: #f5f0e6;
    --surface: #fbf8f1;
    --surface-2: #ede6d6;
    --border: #d5cbb8;
    --ink: #22262e;
    --muted: #5c6472;
    --accent: #2b5f56;
    --accent-soft: #dce9e6;
    --warn: #a23b2a;
    --warn-bg: #f9e8e4;
    --amber: #b46914;
    --mono: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
    --sans: "LXGW WenKai", "PingFang SC", "Microsoft YaHei", system-ui, -apple-system, sans-serif;
  }
  * { box-sizing: border-box; }
  html, body { height: 100%; margin: 0; }
  body {
    background: var(--bg);
    color: var(--ink);
    font-family: var(--sans);
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 10px 16px;
    background: var(--surface);
    border-bottom: 1px solid var(--border);
    flex-wrap: wrap;
  }
  .brand { display: flex; align-items: center; gap: 10px; min-width: 0; }
  .brand h1 { margin: 0; font-size: 16px; font-weight: 700; letter-spacing: 0.01em; }
  .badge {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 2px 8px;
    border-radius: 999px;
    font-size: 12px;
    background: var(--surface-2);
    border: 1px solid var(--border);
    color: var(--ink);
    font-family: var(--mono);
    white-space: nowrap;
  }
  .badge.profile { background: var(--accent-soft); border-color: #9bbcb5; color: #19453e; }
  .badge.warn { background: var(--warn-bg); border-color: #dfaaa0; color: var(--warn); font-family: var(--sans); font-weight: 600; }
  .hidden { display: none !important; }
  .metrics { display: flex; align-items: center; gap: 10px; flex-wrap: wrap; font-size: 12px; color: var(--muted); font-family: var(--mono); }
  .metrics strong { color: var(--ink); }
  .toolbar {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 16px;
    background: var(--surface-2);
    border-bottom: 1px solid var(--border);
    flex-wrap: wrap;
    font-size: 12px;
  }
  .group { display: inline-flex; align-items: center; gap: 6px; padding-right: 10px; border-right: 1px solid var(--border); flex-wrap: wrap; }
  .group:last-child { border-right: none; padding-right: 0; }
  .btn {
    border: 1px solid var(--border);
    background: var(--surface);
    color: var(--ink);
    border-radius: 6px;
    padding: 4px 10px;
    font-size: 12px;
    font-family: inherit;
    cursor: pointer;
    line-height: 1.4;
  }
  .btn:hover { background: #fff; border-color: #b7ac96; }
  .btn.active { background: var(--accent); border-color: var(--accent); color: #fff; }
  .btn.small { padding: 3px 8px; font-family: var(--mono); }
  label.toggle {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    cursor: pointer;
    user-select: none;
    color: var(--ink);
    white-space: nowrap;
  }
  label.toggle input { accent-color: var(--accent); margin: 0; }
  .pen-pill {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 2px 8px;
    border-radius: 999px;
    border: 1px solid var(--border);
    background: var(--surface);
    cursor: pointer;
    font-size: 11px;
    font-family: var(--mono);
  }
  .pen-pill.off { opacity: 0.42; text-decoration: line-through; }
  .swatch { width: 9px; height: 9px; border-radius: 50%; border: 1px solid rgba(0, 0, 0, 0.25); display: inline-block; }
  main { flex: 1; position: relative; min-height: 220px; display: flex; }
  canvas { width: 100%; height: 100%; display: block; cursor: grab; }
  canvas:active { cursor: grabbing; }
  .canvas-hint {
    position: absolute;
    right: 14px;
    bottom: 12px;
    background: rgba(251, 248, 241, 0.9);
    border: 1px solid var(--border);
    border-radius: 6px;
    padding: 3px 8px;
    font-size: 11px;
    color: var(--muted);
    pointer-events: none;
  }
  footer {
    background: var(--surface);
    border-top: 1px solid var(--border);
    padding: 10px 16px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .transport { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
  .scrubber-wrap { flex: 1; min-width: 180px; display: flex; align-items: center; gap: 10px; }
  input[type="range"] { flex: 1; accent-color: var(--accent); cursor: pointer; }
  select {
    border: 1px solid var(--border);
    background: var(--surface);
    color: var(--ink);
    border-radius: 6px;
    padding: 3px 6px;
    font-family: var(--mono);
    font-size: 12px;
  }
  .counter { font-family: var(--mono); font-size: 12px; min-width: 110px; text-align: right; color: var(--ink); }
  .resume-bar {
    display: flex;
    align-items: center;
    gap: 8px;
    background: var(--surface-2);
    border: 1px solid var(--border);
    border-radius: 8px;
    padding: 6px 10px;
    flex-wrap: wrap;
  }
  .resume-meta { font-size: 12px; color: var(--muted); display: inline-flex; align-items: center; gap: 6px; white-space: nowrap; }
  .resume-cmd {
    flex: 1;
    min-width: 200px;
    font-family: var(--mono);
    font-size: 12px;
    background: #fff;
    border: 1px solid var(--border);
    border-radius: 5px;
    padding: 4px 8px;
    color: #19453e;
    overflow-x: auto;
    white-space: nowrap;
  }
</style>
</head>
<body>
<header>
  <div class="brand">
    <h1>Panache 写字机离线笔路回放</h1>
    <span id="profileBadge" class="badge profile hidden"></span>
    <span id="paperBadge" class="badge"></span>
    <span id="bedWarnBadge" class="badge warn hidden">⚠ 超出工作台行程</span>
  </div>
  <div class="metrics">
    <span>落笔 <strong id="mDown">0</strong> mm</span>
    <span>空程 <strong id="mAir">0</strong> mm</span>
    <span>笔画 <strong id="mStrokes">0</strong></span>
    <span>预估 <strong id="mTime">0.0</strong> s</span>
    <span id="mFeed"></span>
  </div>
</header>
<div class="toolbar">
  <div id="pageGroup" class="group"></div>
  <div class="group">
    <label class="toggle"><input id="chkColorGroup" type="checkbox">按换笔分色顺序 (pause-on-color)</label>
    <label class="toggle"><input id="chkAir" type="checkbox" checked>空走虚线</label>
    <label class="toggle"><input id="chkBadges" type="checkbox">落笔序号</label>
    <label class="toggle"><input id="chkPressure" type="checkbox" checked>笔压粗细</label>
    <label class="toggle"><input id="chkGuide" type="checkbox" checked>信纸参考线</label>
    <label class="toggle"><input id="chkBed" type="checkbox" checked>工作台框</label>
  </div>
  <div id="penGroup" class="group"></div>
  <div class="group">
    <button id="btnResetView" class="btn small" type="button" title="重置视图缩放">重置视图</button>
  </div>
</div>
<main>
  <canvas id="cv"></canvas>
  <div class="canvas-hint">滚轮缩放 · 拖拽平移 · Space 播放/暂停 · ←/→ 逐笔 · Home/End 首尾</div>
</main>
<footer>
  <div class="transport">
    <button id="btnHome" class="btn small" type="button" title="跳到开头 (Home)">|◀</button>
    <button id="btnPrev" class="btn small" type="button" title="上一笔 (←)">◀</button>
    <button id="btnPlay" class="btn active" type="button">播放</button>
    <button id="btnNext" class="btn small" type="button" title="下一笔 (→)">▶</button>
    <button id="btnEnd" class="btn small" type="button" title="跳到末尾 (End)">▶|</button>
    <label style="font-size:12px;color:var(--muted);display:inline-flex;align-items:center;gap:4px;">倍速
      <select id="selSpeed">
        <option value="0.25">0.25x</option>
        <option value="0.5">0.5x</option>
        <option value="1" selected>1x</option>
        <option value="2">2x</option>
        <option value="4">4x</option>
        <option value="8">8x</option>
        <option value="16">16x</option>
      </select>
    </label>
    <div class="scrubber-wrap">
      <input id="scrubber" type="range" min="0" max="0" value="0" step="1">
      <span id="counter" class="counter">0 / 0</span>
    </div>
  </div>
  <div class="resume-bar">
    <span class="resume-meta" id="resumeMeta">断点续写定位：</span>
    <code id="resumeCmd" class="resume-cmd"></code>
    <button id="btnCopy" class="btn small" type="button">复制续写命令</button>
  </div>
</footer>
<script id="panache-plotter-data" type="application/json">"#;

const HTML_TAIL: &str = r##"</script>
<script>
(() => {
  "use strict";
  const raw = document.getElementById("panache-plotter-data").textContent;
  const DATA = JSON.parse(raw);
  const PLOT = DATA.plotter;
  const VIEW = DATA.viewer;
  const pages = PLOT.pages || [];
  const pagesMeta = VIEW.pages_meta || [];

  const state = {
    pageIdx: 0,
    strokeIdx: 0,
    partialT: 1,
    playing: false,
    speed: 1,
    colorGrouped: Boolean(VIEW.pause_on_color),
    showAir: true,
    showBadges: false,
    showPressure: true,
    showGuide: true,
    showBed: true,
    hiddenPens: new Set(),
    zoom: 1,
    panX: 0,
    panY: 0,
    orderedStrokes: [],
    penPalette: [],
    lastTs: 0,
  };

  const el = (id) => document.getElementById(id);
  const cv = el("cv");
  const ctx = cv.getContext("2d");

  function fmt(n, digits = 1) {
    return Number.isFinite(n) ? n.toFixed(digits) : "0";
  }

  function currentPage() {
    return pages[state.pageIdx] || { width_mm: 148, height_mm: 210, blocks: [], pens: [], guide: { ruling_y_mm: [] }, stats: {} };
  }

  function currentMeta() {
    return pagesMeta[state.pageIdx] || { page_number: state.pageIdx + 1, estimated_seconds: 0, pen_down_mm: 0, air_travel_mm: 0 };
  }

  function buildStrokes() {
    const pg = currentPage();
    const sr = currentMeta().stroke_range;
    const chkCG = el("chkColorGroup");
    if (sr) {
      state.colorGrouped = Boolean(sr.color_grouped);
      chkCG.checked = state.colorGrouped;
      chkCG.disabled = true;
      chkCG.title = "当前文件已按 --stroke-range 预切片，顺序已固定";
    } else {
      chkCG.disabled = false;
      chkCG.title = "";
    }
    const flat = [];
    for (const blk of pg.blocks || []) {
      for (const s of blk.strokes || []) {
        if (!Array.isArray(s.pts) || s.pts.length < 1) continue;
        let len = 0;
        const cum = [0];
        for (let i = 1; i < s.pts.length; i++) {
          const dx = s.pts[i][0] - s.pts[i - 1][0];
          const dy = s.pts[i][1] - s.pts[i - 1][1];
          len += Math.hypot(dx, dy);
          cum.push(len);
        }
        flat.push({
          pts: s.pts,
          pressure: Array.isArray(s.pressure) ? s.pressure : [],
          widthsMm: Array.isArray(s.widths_mm) && s.widths_mm.length === s.pts.length ? s.widths_mm : null,
          color: s.color || "#1c1e26",
          penIndex: s.pen_index || 1,
          kind: s.kind || "centerline",
          blockId: blk.id || "",
          lengthMm: len,
          cum,
        });
      }
    }
    const ordered = [];
    if (state.colorGrouped) {
      const seenColors = [];
      for (const s of flat) {
        if (!seenColors.includes(s.color)) seenColors.push(s.color);
      }
      for (const col of seenColors) {
        for (const s of flat) {
          if (s.color === col) ordered.push(s);
        }
      }
    } else {
      for (const s of flat) ordered.push(s);
    }
    const counts = new Map();
    for (const s of ordered) {
      counts.set(s.color, (counts.get(s.color) || 0) + 1);
    }
    const palette = [];
    let pIdx = 1;
    for (const [color, count] of counts.entries()) {
      palette.push({ index: pIdx++, color, count });
    }
    state.orderedStrokes = ordered;
    state.penPalette = palette;
    state.hiddenPens.clear();
  }

  function renderPageButtons() {
    const grp = el("pageGroup");
    grp.innerHTML = "";
    if (pages.length <= 1) {
      const span = document.createElement("span");
      span.className = "badge";
      span.textContent = "第 " + currentMeta().page_number + " 页";
      grp.appendChild(span);
      return;
    }
    pages.forEach((_, idx) => {
      const b = document.createElement("button");
      b.type = "button";
      b.className = "btn small" + (idx === state.pageIdx ? " active" : "");
      const num = (pagesMeta[idx] && pagesMeta[idx].page_number) || idx + 1;
      b.textContent = "第 " + num + " 页";
      b.addEventListener("click", () => {
        if (state.pageIdx === idx) return;
        state.playing = false;
        updatePlayLabel();
        state.pageIdx = idx;
        buildStrokes();
        state.strokeIdx = state.orderedStrokes.length;
        state.partialT = 1;
        syncScrubber();
        renderPageButtons();
        renderPenPills();
        updateHeader();
        updateResumeBar();
        fitView();
        draw();
      });
      grp.appendChild(b);
    });
  }

  function renderPenPills() {
    const grp = el("penGroup");
    grp.innerHTML = "";
    for (const p of state.penPalette) {
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = "pen-pill" + (state.hiddenPens.has(p.color) ? " off" : "");
      const sw = document.createElement("span");
      sw.className = "swatch";
      sw.style.background = p.color;
      btn.appendChild(sw);
      btn.appendChild(document.createTextNode("P" + p.index + " " + p.color + " (" + p.count + ")"));
      btn.addEventListener("click", () => {
        if (state.hiddenPens.has(p.color)) state.hiddenPens.delete(p.color);
        else state.hiddenPens.add(p.color);
        renderPenPills();
        draw();
      });
      grp.appendChild(btn);
    }
  }

  function updateHeader() {
    const pg = currentPage();
    const meta = currentMeta();
    const pb = el("profileBadge");
    if (VIEW.profile) {
      pb.textContent = VIEW.profile;
      pb.classList.remove("hidden");
    } else {
      pb.classList.add("hidden");
    }
    const preset = pg.preset_name ? " · " + pg.preset_name : "";
    el("paperBadge").textContent = fmt(pg.width_mm, 1) + "×" + fmt(pg.height_mm, 1) + " mm" + preset;
    el("mDown").textContent = fmt(meta.pen_down_mm, 1);
    const sameOrderAsCli = state.colorGrouped === Boolean(VIEW.pause_on_color);
    let airMm = meta.air_travel_mm;
    if (!sameOrderAsCli) {
      let sum = 0;
      let prev = null;
      for (const s of state.orderedStrokes) {
        if (prev !== null) sum += Math.hypot(s.pts[0][0] - prev[0], s.pts[0][1] - prev[1]);
        prev = s.pts[s.pts.length - 1];
      }
      airMm = sum;
    }
    el("mAir").textContent = fmt(airMm, 1);
    el("mStrokes").textContent = String(state.orderedStrokes.length);
    el("mTime").textContent = sameOrderAsCli
      ? fmt(meta.estimated_seconds, 1)
      : fmt(meta.estimated_seconds, 1) + "*";
    if (VIEW.kinematics) {
      el("mFeed").textContent =
        "绘制 " + Math.round(VIEW.kinematics.draw_feed_mm_min) +
        " / 空走 " + Math.round(VIEW.kinematics.travel_feed_mm_min) + " mm/min" +
        (sameOrderAsCli ? "" : " (*为初始导出预估)");
    }
    const warn = el("bedWarnBadge");
    let over = false;
    if (Array.isArray(VIEW.bed_mm) && VIEW.bed_mm.length === 2) {
      const [bw, bh] = VIEW.bed_mm;
      if (pg.width_mm > bw + 0.01 || pg.height_mm > bh + 0.01) over = true;
      const bb = pg.stats && pg.stats.ink_bbox_mm;
      if (
        Array.isArray(bb) &&
        bb.length === 4 &&
        (bb[0] < -0.01 || bb[1] < -0.01 || bb[2] > bw + 0.01 || bb[3] > bh + 0.01)
      ) {
        over = true;
      }
    }
    warn.classList.toggle("hidden", !over);
  }

  function syncScrubber() {
    const sc = el("scrubber");
    const n = state.orderedStrokes.length;
    sc.max = String(n);
    sc.value = String(state.strokeIdx);
    el("counter").textContent = state.strokeIdx + " / " + n;
  }

  function updatePlayLabel() {
    el("btnPlay").textContent = state.playing ? "暂停" : "播放";
  }

  function updateResumeBar() {
    const n = state.orderedStrokes.length;
    const meta = currentMeta();
    const sr = meta.stroke_range;
    const k = Math.max(0, Math.min(n, state.strokeIdx));
    const displayK = k === 0 ? 1 : k;
    const globalK = sr ? sr.start + (displayK - 1) : displayK;
    const total = sr ? sr.total_strokes : n;

    const parts = ["panache-plot"];
    if (VIEW.profile) {
      parts.push("--profile", VIEW.profile);
    }
    if (state.colorGrouped && !VIEW.profile_implies_color_grouping) {
      parts.push("--pause-on-color");
    } else if (!state.colorGrouped && VIEW.profile_implies_color_grouping && VIEW.profile !== "hp7475a") {
      parts.push("--no-pause-on-color");
    } else if (!state.colorGrouped && VIEW.profile === "hp7475a") {
      parts.push("--no-pen-carousel");
    }
    const pageNum = meta.page_number || 1;
    if (pages.length > 1 || (VIEW.selected_page && VIEW.selected_page > 1)) {
      parts.push("--page", String(pageNum));
    }
    parts.push("--stroke-range", globalK + "..");
    el("resumeCmd").textContent = n === 0 ? "（当前页无笔画）" : parts.join(" ");

    const rm = el("resumeMeta");
    rm.innerHTML = "";
    if (n === 0) {
      rm.textContent = "当前页无笔画";
      return;
    }
    if (k === 0) {
      rm.textContent = "未落笔（准备从第 " + globalK + " / " + total + " 笔续写）";
      return;
    }
    const s = state.orderedStrokes[k - 1];
    const sw = document.createElement("span");
    sw.className = "swatch";
    sw.style.background = s.color;
    rm.appendChild(sw);
    const p0 = s.pts[0];
    let widthInfo = "";
    if (s.widthsMm && s.widthsMm.length > 0) {
      let minW = Infinity;
      let maxW = -Infinity;
      for (const wv of s.widthsMm) {
        if (!Number.isFinite(wv)) continue;
        if (wv < minW) minW = wv;
        if (wv > maxW) maxW = wv;
      }
      if (Number.isFinite(minW) && Number.isFinite(maxW)) {
        widthInfo = " · 笔宽 " + fmt(minW, 2) + "–" + fmt(maxW, 2) + " mm";
      }
    }
    rm.appendChild(document.createTextNode(
      "第 " + globalK + " / " + total + " 笔 · " + s.kind + " · (" + fmt(p0[0], 1) + ", " + fmt(p0[1], 1) + ") mm" + widthInfo
    ));
  }

  function resizeCanvas() {
    const dpr = Math.max(1, window.devicePixelRatio || 1);
    const rect = cv.getBoundingClientRect();
    const w = Math.max(1, Math.round(rect.width * dpr));
    const h = Math.max(1, Math.round(rect.height * dpr));
    if (cv.width !== w || cv.height !== h) {
      cv.width = w;
      cv.height = h;
    }
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  }

  function fitView() {
    const rect = cv.getBoundingClientRect();
    const pg = currentPage();
    let maxW = pg.width_mm;
    let maxH = pg.height_mm;
    if (state.showBed && Array.isArray(VIEW.bed_mm) && VIEW.bed_mm.length === 2) {
      maxW = Math.max(maxW, VIEW.bed_mm[0]);
      maxH = Math.max(maxH, VIEW.bed_mm[1]);
    }
    const pad = 42;
    const sx = (Math.max(120, rect.width) - pad * 2) / Math.max(1, maxW);
    const sy = (Math.max(120, rect.height) - pad * 2) / Math.max(1, maxH);
    state.zoom = Math.max(0.2, Math.min(sx, sy));
    state.panX = (rect.width - maxW * state.zoom) * 0.5;
    state.panY = (rect.height - maxH * state.zoom) * 0.5;
  }

  function drawStrokePath(s, limitT, widthPx, color, alpha, widthScale = 0) {
    const pts = s.pts;
    if (pts.length === 0) return;
    ctx.save();
    ctx.globalAlpha = alpha;
    ctx.strokeStyle = color;
    ctx.lineCap = "round";
    ctx.lineJoin = "round";
    if (pts.length === 1) {
      ctx.fillStyle = color;
      ctx.beginPath();
      ctx.arc(pts[0][0], pts[0][1], Math.max(widthPx * 0.55, 0.15), 0, Math.PI * 2);
      ctx.fill();
      ctx.restore();
      return;
    }
    const targetLen = limitT >= 1 ? s.lengthMm : Math.max(0, limitT * s.lengthMm);
    const usePhysicalWidths =
      state.showPressure && widthScale > 0 && s.widthsMm && s.widthsMm.length === pts.length;
    if (usePhysicalWidths) {
      let tip = pts[0];
      const minPx = 0.55 / state.zoom;
      for (let i = 1; i < pts.length; i++) {
        const w0 = Number.isFinite(s.widthsMm[i - 1]) ? s.widthsMm[i - 1] : 0.35;
        const w1 = Number.isFinite(s.widthsMm[i]) ? s.widthsMm[i] : 0.35;
        if (limitT >= 1 || s.cum[i] <= targetLen) {
          ctx.lineWidth = Math.max(minPx, 0.5 * (w0 + w1) * widthScale);
          ctx.beginPath();
          ctx.moveTo(pts[i - 1][0], pts[i - 1][1]);
          ctx.lineTo(pts[i][0], pts[i][1]);
          ctx.stroke();
          tip = pts[i];
        } else {
          const segLen = Math.max(1e-6, s.cum[i] - s.cum[i - 1]);
          const frac = Math.max(0, Math.min(1, (targetLen - s.cum[i - 1]) / segLen));
          const wt = w0 + (w1 - w0) * frac;
          tip = [
            pts[i - 1][0] + (pts[i][0] - pts[i - 1][0]) * frac,
            pts[i - 1][1] + (pts[i][1] - pts[i - 1][1]) * frac,
          ];
          ctx.lineWidth = Math.max(minPx, 0.5 * (w0 + wt) * widthScale);
          ctx.beginPath();
          ctx.moveTo(pts[i - 1][0], pts[i - 1][1]);
          ctx.lineTo(tip[0], tip[1]);
          ctx.stroke();
          break;
        }
      }
      ctx.restore();
      return tip;
    }
    const usePressure = state.showPressure && s.pressure.length === pts.length && limitT >= 1;
    if (usePressure && pts.length <= 256) {
      for (let i = 1; i < pts.length; i++) {
        const p0 = Number.isFinite(s.pressure[i - 1]) ? s.pressure[i - 1] : 0.7;
        const p1 = Number.isFinite(s.pressure[i]) ? s.pressure[i] : 0.7;
        const p = 0.5 * (p0 + p1);
        ctx.lineWidth = widthPx * (0.45 + 0.9 * p);
        ctx.beginPath();
        ctx.moveTo(pts[i - 1][0], pts[i - 1][1]);
        ctx.lineTo(pts[i][0], pts[i][1]);
        ctx.stroke();
      }
      ctx.restore();
      return pts[pts.length - 1];
    }
    ctx.lineWidth = widthPx;
    ctx.beginPath();
    ctx.moveTo(pts[0][0], pts[0][1]);
    let tip = pts[0];
    for (let i = 1; i < pts.length; i++) {
      if (limitT >= 1 || s.cum[i] <= targetLen) {
        ctx.lineTo(pts[i][0], pts[i][1]);
        tip = pts[i];
      } else {
        const segLen = Math.max(1e-6, s.cum[i] - s.cum[i - 1]);
        const frac = Math.max(0, Math.min(1, (targetLen - s.cum[i - 1]) / segLen));
        tip = [
          pts[i - 1][0] + (pts[i][0] - pts[i - 1][0]) * frac,
          pts[i - 1][1] + (pts[i][1] - pts[i - 1][1]) * frac,
        ];
        ctx.lineTo(tip[0], tip[1]);
        break;
      }
    }
    ctx.stroke();
    ctx.restore();
    return tip;
  }

  function draw() {
    resizeCanvas();
    const rect = cv.getBoundingClientRect();
    ctx.clearRect(0, 0, rect.width, rect.height);
    ctx.fillStyle = "#e8e1d2";
    ctx.fillRect(0, 0, rect.width, rect.height);

    const pg = currentPage();
    const z = state.zoom;
    ctx.save();
    ctx.translate(state.panX, state.panY);
    ctx.scale(z, z);

    // Optional machine bed envelope (top-left mm origin).
    if (state.showBed && Array.isArray(VIEW.bed_mm) && VIEW.bed_mm.length === 2) {
      const [bw, bh] = VIEW.bed_mm;
      ctx.save();
      ctx.strokeStyle = "rgba(43, 95, 86, 0.55)";
      ctx.lineWidth = 1.4 / z;
      ctx.setLineDash([6 / z, 4 / z]);
      ctx.strokeRect(0, 0, bw, bh);
      ctx.setLineDash([]);
      ctx.fillStyle = "rgba(43, 95, 86, 0.78)";
      ctx.font = Math.max(10 / z, 2.2) + "px " + getComputedStyle(document.body).getPropertyValue("--mono");
      ctx.fillText("BED " + Math.round(bw) + "×" + Math.round(bh) + " mm", 2 / z, -5 / z);
      ctx.restore();
    }

    // Paper background.
    ctx.save();
    ctx.fillStyle = "#fffdf8";
    ctx.shadowColor = "rgba(34, 38, 46, 0.14)";
    ctx.shadowBlur = 12;
    ctx.shadowOffsetY = 3;
    ctx.fillRect(0, 0, pg.width_mm, pg.height_mm);
    ctx.restore();
    ctx.strokeStyle = "#cbc0ac";
    ctx.lineWidth = 1 / z;
    ctx.strokeRect(0, 0, pg.width_mm, pg.height_mm);

    // Ruling guides & margins.
    if (state.showGuide && pg.guide) {
      const g = pg.guide;
      if (Array.isArray(g.ruling_y_mm) && g.ruling_y_mm.length > 0) {
        ctx.save();
        ctx.strokeStyle = "rgba(68, 118, 148, 0.25)";
        ctx.lineWidth = 0.7 / z;
        const hasGridCols =
          g.style === "grid" &&
          Array.isArray(g.ruling_x_mm) &&
          g.ruling_x_mm.length >= 2 &&
          g.ruling_y_mm.length >= 2;
        const lx = hasGridCols ? g.ruling_x_mm[0] : (g.left_margin_mm || 0);
        const rx = hasGridCols
          ? g.ruling_x_mm[g.ruling_x_mm.length - 1]
          : pg.width_mm - (g.right_margin_mm || 0);
        for (const y of g.ruling_y_mm) {
          ctx.beginPath();
          ctx.moveTo(lx, y);
          ctx.lineTo(rx, y);
          ctx.stroke();
        }
        if (hasGridCols) {
          const ty = g.ruling_y_mm[0];
          const by = g.ruling_y_mm[g.ruling_y_mm.length - 1];
          for (const x of g.ruling_x_mm) {
            ctx.beginPath();
            ctx.moveTo(x, ty);
            ctx.lineTo(x, by);
            ctx.stroke();
          }
        }
        ctx.restore();
      }
      if (VIEW.fiducials_top_left_mm) {
        const { a, b } = VIEW.fiducials_top_left_mm;
        ctx.save();
        ctx.strokeStyle = "rgba(180, 105, 20, 0.65)";
        ctx.lineWidth = 0.9 / z;
        for (const pt of [a, b]) {
          if (!Array.isArray(pt)) continue;
          ctx.beginPath();
          ctx.moveTo(pt[0] - 2.5, pt[1]);
          ctx.lineTo(pt[0] + 2.5, pt[1]);
          ctx.moveTo(pt[0], pt[1] - 2.5);
          ctx.lineTo(pt[0], pt[1] + 2.5);
          ctx.stroke();
        }
        ctx.restore();
      }
    }

    const strokes = state.orderedStrokes;
    const penMm = Math.max(PLOT.pen_mm || 0.35, 0.15);
    const baseW = Math.max(penMm, 1.0 / z);
    const limit = state.strokeIdx;

    // Ghost remaining strokes so layout stays legible when scrubbing.
    for (let i = limit; i < strokes.length; i++) {
      const s = strokes[i];
      if (state.hiddenPens.has(s.color)) continue;
      drawStrokePath(s, 1, Math.max(baseW * 0.8, 0.7 / z), "#8e96a3", 0.18);
    }

    // Air-travel dashed connectors up to current stroke.
    if (state.showAir && limit > 0) {
      let hasPrev = false;
      let prevEnd = [0, 0];
      let prevColor = null;
      ctx.save();
      ctx.setLineDash([4 / z, 4 / z]);
      for (let i = 0; i < limit; i++) {
        const s = strokes[i];
        if (state.hiddenPens.has(s.color)) continue;
        const p0 = s.pts[0];
        if (hasPrev && Math.hypot(p0[0] - prevEnd[0], p0[1] - prevEnd[1]) > 0.15) {
          const isSwap = prevColor !== null && prevColor !== s.color;
          ctx.strokeStyle = isSwap ? "rgba(180, 105, 20, 0.65)" : "rgba(43, 95, 86, 0.32)";
          ctx.lineWidth = (isSwap ? 1.4 : 0.9) / z;
          ctx.beginPath();
          ctx.moveTo(prevEnd[0], prevEnd[1]);
          ctx.lineTo(p0[0], p0[1]);
          ctx.stroke();
        }
        hasPrev = true;
        prevEnd = s.pts[s.pts.length - 1];
        prevColor = s.color;
      }
      ctx.restore();
    }

    // Played strokes 1..=limit.
    let activeTip = null;
    for (let i = 0; i < limit; i++) {
      const s = strokes[i];
      if (state.hiddenPens.has(s.color)) continue;
      const isCurrent = i === limit - 1;
      const t = isCurrent ? state.partialT : 1;
      const widthScale = isCurrent ? 1.45 : 1.0;
      const tip = drawStrokePath(s, t, baseW * widthScale, s.color, 1, widthScale);
      if (isCurrent) activeTip = tip || s.pts[s.pts.length - 1];
    }

    // Highlight current stroke start + active pen nib.
    if (limit > 0 && !state.hiddenPens.has(strokes[limit - 1].color)) {
      const cur = strokes[limit - 1];
      const p0 = cur.pts[0];
      ctx.save();
      ctx.fillStyle = "#fff";
      ctx.strokeStyle = "#b46914";
      ctx.lineWidth = 1.6 / z;
      ctx.beginPath();
      ctx.arc(p0[0], p0[1], 3.2 / z, 0, Math.PI * 2);
      ctx.fill();
      ctx.stroke();
      if (activeTip) {
        ctx.fillStyle = "#d93829";
        ctx.beginPath();
        ctx.arc(activeTip[0], activeTip[1], 4.2 / z, 0, Math.PI * 2);
        ctx.fill();
        ctx.strokeStyle = "#fff";
        ctx.lineWidth = 1.2 / z;
        ctx.stroke();
      }
      ctx.restore();
    }

    // Optional 1-based stroke index badges.
    if (state.showBadges && limit > 0) {
      const step = limit > 120 ? Math.ceil(limit / 80) : 1;
      ctx.save();
      ctx.font = "bold " + (10 / z) + "px " + getComputedStyle(document.body).getPropertyValue("--mono");
      ctx.textAlign = "center";
      ctx.textBaseline = "middle";
      const r = 7.5 / z;
      for (let i = 0; i < limit; i++) {
        const isLast = i === limit - 1;
        if (!isLast && i !== 0 && (i + 1) % step !== 0) continue;
        const s = strokes[i];
        if (state.hiddenPens.has(s.color)) continue;
        const p = s.pts[0];
        ctx.fillStyle = isLast ? "#b46914" : "#2b5f56";
        ctx.beginPath();
        ctx.arc(p[0], p[1], r, 0, Math.PI * 2);
        ctx.fill();
        ctx.fillStyle = "#fff";
        ctx.fillText(String(i + 1), p[0], p[1] + 0.3 / z);
      }
      ctx.restore();
    }

    ctx.restore();
  }

  function stepFrame(ts) {
    if (!state.playing) return;
    if (!state.lastTs) state.lastTs = ts;
    const dt = Math.max(0, Math.min(0.1, (ts - state.lastTs) / 1000));
    state.lastTs = ts;
    const feedMmPerSec = Math.max(5, ((VIEW.kinematics && VIEW.kinematics.draw_feed_mm_min) || 1800) / 60);
    let budgetMm = dt * feedMmPerSec * state.speed;
    while (budgetMm > 0 && state.playing) {
      if (state.strokeIdx <= 0) {
        if (state.orderedStrokes.length === 0) {
          state.playing = false;
          break;
        }
        state.strokeIdx = 1;
        state.partialT = 0;
      }
      const cur = state.orderedStrokes[state.strokeIdx - 1];
      const len = Math.max(cur.lengthMm, 1.5);
      const remMm = (1 - state.partialT) * len;
      if (budgetMm < remMm) {
        state.partialT += budgetMm / len;
        budgetMm = 0;
      } else {
        budgetMm -= remMm;
        state.partialT = 1;
        if (state.strokeIdx >= state.orderedStrokes.length) {
          state.playing = false;
          break;
        }
        state.strokeIdx += 1;
        state.partialT = 0;
      }
    }
    syncScrubber();
    updateResumeBar();
    draw();
    if (state.playing) requestAnimationFrame(stepFrame);
    else updatePlayLabel();
  }

  function togglePlay() {
    if (state.orderedStrokes.length === 0) return;
    state.playing = !state.playing;
    if (state.playing) {
      if (state.strokeIdx >= state.orderedStrokes.length) {
        state.strokeIdx = 1;
        state.partialT = 0;
      }
      state.lastTs = 0;
      updatePlayLabel();
      requestAnimationFrame(stepFrame);
    } else {
      updatePlayLabel();
    }
  }

  function jumpTo(idx) {
    state.playing = false;
    updatePlayLabel();
    state.strokeIdx = Math.max(0, Math.min(state.orderedStrokes.length, idx));
    state.partialT = 1;
    syncScrubber();
    updateResumeBar();
    draw();
  }

  // Pan & zoom interactions.
  let dragging = false;
  let dragStart = [0, 0];
  cv.addEventListener("pointerdown", (e) => {
    dragging = true;
    dragStart = [e.clientX - state.panX, e.clientY - state.panY];
    cv.setPointerCapture(e.pointerId);
  });
  cv.addEventListener("pointermove", (e) => {
    if (!dragging) return;
    state.panX = e.clientX - dragStart[0];
    state.panY = e.clientY - dragStart[1];
    draw();
  });
  cv.addEventListener("pointerup", () => { dragging = false; });
  cv.addEventListener("pointercancel", () => { dragging = false; });
  cv.addEventListener("lostpointercapture", () => { dragging = false; });
  cv.addEventListener("wheel", (e) => {
    e.preventDefault();
    const rect = cv.getBoundingClientRect();
    const mx = e.clientX - rect.left;
    const my = e.clientY - rect.top;
    const wx = (mx - state.panX) / state.zoom;
    const wy = (my - state.panY) / state.zoom;
    const factor = e.deltaY < 0 ? 1.15 : 1 / 1.15;
    state.zoom = Math.max(0.2, Math.min(40, state.zoom * factor));
    state.panX = mx - wx * state.zoom;
    state.panY = my - wy * state.zoom;
    draw();
  }, { passive: false });

  // Controls wiring.
  el("chkColorGroup").checked = state.colorGrouped;
  el("chkColorGroup").addEventListener("change", (e) => {
    state.playing = false;
    updatePlayLabel();
    state.colorGrouped = e.target.checked;
    buildStrokes();
    state.strokeIdx = Math.min(state.strokeIdx, state.orderedStrokes.length);
    if (state.strokeIdx === 0 && state.orderedStrokes.length > 0) state.strokeIdx = state.orderedStrokes.length;
    state.partialT = 1;
    syncScrubber();
    renderPenPills();
    updateHeader();
    updateResumeBar();
    draw();
  });
  el("chkAir").addEventListener("change", (e) => { state.showAir = e.target.checked; draw(); });
  el("chkBadges").addEventListener("change", (e) => { state.showBadges = e.target.checked; draw(); });
  el("chkPressure").addEventListener("change", (e) => { state.showPressure = e.target.checked; draw(); });
  el("chkGuide").addEventListener("change", (e) => { state.showGuide = e.target.checked; draw(); });
  el("chkBed").addEventListener("change", (e) => { state.showBed = e.target.checked; draw(); });
  el("btnResetView").addEventListener("click", () => { fitView(); draw(); });
  el("btnHome").addEventListener("click", () => jumpTo(0));
  el("btnPrev").addEventListener("click", () => jumpTo(state.strokeIdx - 1));
  el("btnPlay").addEventListener("click", togglePlay);
  el("btnNext").addEventListener("click", () => jumpTo(state.strokeIdx + 1));
  el("btnEnd").addEventListener("click", () => jumpTo(state.orderedStrokes.length));
  el("selSpeed").addEventListener("change", (e) => { state.speed = parseFloat(e.target.value) || 1; });
  el("scrubber").addEventListener("input", (e) => jumpTo(parseInt(e.target.value, 10) || 0));
  el("btnCopy").addEventListener("click", async () => {
    const cmd = el("resumeCmd").textContent;
    if (!cmd || state.orderedStrokes.length === 0) return;
    let ok = false;
    try {
      if (navigator.clipboard && navigator.clipboard.writeText) {
        await navigator.clipboard.writeText(cmd);
        ok = true;
      }
    } catch (_) {}
    if (!ok) {
      const ta = document.createElement("textarea");
      ta.value = cmd;
      ta.style.position = "fixed";
      ta.style.opacity = "0";
      document.body.appendChild(ta);
      ta.select();
      try { ok = document.execCommand("copy"); } catch (_) {}
      document.body.removeChild(ta);
    }
    const btn = el("btnCopy");
    btn.textContent = ok ? "已复制" : "请手动复制";
    setTimeout(() => { btn.textContent = "复制续写命令"; }, 1400);
  });

  window.addEventListener("keydown", (e) => {
    const tag = e.target && e.target.tagName;
    if (tag === "INPUT" || tag === "SELECT") return;
    if (e.code === "Space" && tag !== "BUTTON") { e.preventDefault(); togglePlay(); }
    else if (e.code === "ArrowLeft") { e.preventDefault(); jumpTo(state.strokeIdx - 1); }
    else if (e.code === "ArrowRight") { e.preventDefault(); jumpTo(state.strokeIdx + 1); }
    else if (e.code === "Home") { e.preventDefault(); jumpTo(0); }
    else if (e.code === "End") { e.preventDefault(); jumpTo(state.orderedStrokes.length); }
  });
  window.addEventListener("resize", () => { draw(); });

  buildStrokes();
  state.strokeIdx = state.orderedStrokes.length;
  state.partialT = 1;
  renderPageButtons();
  renderPenPills();
  updateHeader();
  syncScrubber();
  updateResumeBar();
  fitView();
  draw();
})();
</script>
</body>
</html>
"##;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse_args;
    use handwriting_core::writerstudio::{self, CalibrationSpec, StrokeRange};

    #[test]
    fn escape_json_for_script_neutralizes_script_breakout_and_roundtrips() {
        let val = json!({
            "note": "</script><script>alert(1)</script><!--a&b\u{2028}\u{2029}-->"
        });
        let raw = serde_json::to_string(&val).unwrap();
        let escaped = escape_json_for_script(&raw);
        assert!(!escaped.contains("</script"));
        assert!(!escaped.contains("<!--"));
        assert!(!escaped.contains('&'));
        assert!(!escaped.contains('\u{2028}'));
        assert!(!escaped.contains('\u{2029}'));
        let decoded: Value = serde_json::from_str(&escaped).unwrap();
        assert_eq!(decoded, val);
    }

    #[test]
    fn html_preview_is_strictly_offline_and_embeds_viewer_metadata() {
        let cli = parse_args(
            [
                "--calibration",
                "--profile",
                "klipper-pen",
                "--format",
                "html",
            ]
            .into_iter()
            .map(str::to_owned),
        )
        .unwrap();
        let spec = CalibrationSpec {
            width_mm: 148.0,
            height_mm: 210.0,
            pen_mm: 0.35,
        };
        let mut book = writerstudio::calibration_book(spec).unwrap();
        book.slice_page_strokes(0, StrokeRange::parse("3..8").unwrap(), true)
            .unwrap();
        let gcode_cfg = crate::build_gcode_config(&cli).unwrap();
        let mut out = Vec::new();
        write_html_preview(
            &cli,
            &book,
            &gcode_cfg,
            Some(spec),
            &mut out,
            &Cancellation::default(),
        )
        .unwrap();
        let html = String::from_utf8(out).unwrap();
        assert!(html.contains("default-src 'none'"));
        assert!(!html.contains("http://"));
        assert!(!html.contains("https://"));
        let start = html
            .find(r#"<script id="panache-plotter-data" type="application/json">"#)
            .unwrap()
            + r#"<script id="panache-plotter-data" type="application/json">"#.len();
        let end = html[start..].find("</script>").unwrap() + start;
        let doc: Value = serde_json::from_str(&html[start..end]).unwrap();
        assert_eq!(doc["plotter"]["format"], "panache-plotter");
        assert_eq!(doc["viewer"]["profile"], "klipper-pen");
        assert_eq!(doc["viewer"]["bed_mm"], json!([220.0, 220.0]));
        assert_eq!(doc["viewer"]["pause_on_color"], true);
        assert_eq!(doc["viewer"]["pages_meta"][0]["stroke_range"]["start"], 3);
        assert_eq!(doc["viewer"]["pages_meta"][0]["stroke_range"]["end"], 8);
        assert!(doc["viewer"]["fiducials_top_left_mm"]["a"].is_array());
    }
}
