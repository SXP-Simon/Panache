//! Zero-dependency Markdown & LaTeX preprocessor for `panache-plot`.
//!
//! Converts common Markdown structure (ATX headings, emphasis, GFM pipe tables,
//! fenced code blocks, page breaks) and inline/display LaTeX math (`$...$`,
//! `$$...$$`, `\(...\)`, `\[...\]`, scripts, `\frac`, `\sqrt`, `\binom`,
//! `\boxed`, `\cancel`, math alphabets, accents, matrices/cases, Greek & math
//! macros) into Panache's native engine notation.

const MAX_DEPTH: usize = 24;
const COLOR_OPEN: char = '\u{FDD0}';
const COLOR_SEP: char = '\u{FDD1}';
const COLOR_CLOSE: char = '\u{FDD2}';

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct ColorSpan {
    pub start_utf16: u32,
    pub end_utf16: u32,
    pub rgb: [u8; 3],
}

pub(super) fn parse_pen_color(spec: &str) -> Option<[u8; 3]> {
    let trimmed = spec.trim();
    if trimmed.is_empty() {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    match lower.as_str() {
        "black" => return Some([31, 36, 48]),
        "red" => return Some([200, 35, 45]),
        "blue" => return Some([29, 95, 167]),
        "green" => return Some([30, 130, 76]),
        "orange" => return Some([211, 84, 0]),
        "purple" => return Some([125, 60, 152]),
        "brown" => return Some([121, 85, 72]),
        "gray" | "grey" => return Some([110, 118, 129]),
        _ => {}
    }
    let hex = lower.strip_prefix('#').unwrap_or(&lower);
    if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    match hex.len() {
        3 => {
            let expand = |i: usize| u8::from_str_radix(&hex[i..i + 1], 16).ok().map(|v| v * 17);
            Some([expand(0)?, expand(1)?, expand(2)?])
        }
        6 => Some([
            u8::from_str_radix(&hex[0..2], 16).ok()?,
            u8::from_str_radix(&hex[2..4], 16).ok()?,
            u8::from_str_radix(&hex[4..6], 16).ok()?,
        ]),
        _ => None,
    }
}

fn wrap_color(out: &mut String, color_raw: &str, body: &str) {
    if let Some([r, g, b]) = parse_pen_color(color_raw)
        && !body.is_empty()
    {
        out.push(COLOR_OPEN);
        out.push_str(&format!("{r:02x}{g:02x}{b:02x}"));
        out.push(COLOR_SEP);
        out.push_str(body);
        out.push(COLOR_CLOSE);
    } else {
        out.push_str(body);
    }
}

fn extract_color_spans(raw: &str) -> (String, Vec<ColorSpan>) {
    let mut clean = String::with_capacity(raw.len());
    let mut spans = Vec::new();
    let mut stack: Vec<(u32, [u8; 3])> = Vec::new();
    let mut utf16_pos = 0u32;
    let mut chars = raw.chars();
    while let Some(ch) = chars.next() {
        match ch {
            COLOR_OPEN => {
                let mut hex = String::with_capacity(6);
                for _ in 0..6 {
                    if let Some(h) = chars.next() {
                        hex.push(h);
                    }
                }
                if chars.next() == Some(COLOR_SEP)
                    && let Some(rgb) = parse_pen_color(&hex)
                {
                    stack.push((utf16_pos, rgb));
                }
            }
            COLOR_CLOSE => {
                if let Some((start_utf16, rgb)) = stack.pop()
                    && utf16_pos > start_utf16
                {
                    spans.push(ColorSpan {
                        start_utf16,
                        end_utf16: utf16_pos,
                        rgb,
                    });
                }
            }
            COLOR_SEP => {}
            other => {
                clean.push(other);
                utf16_pos = utf16_pos.saturating_add(other.len_utf16() as u32);
            }
        }
    }
    (clean, spans)
}

#[allow(dead_code)]
pub(super) fn prepare(source: &str) -> String {
    prepare_with_colors(source).0
}

pub(super) fn prepare_with_colors(source: &str) -> (String, Vec<ColorSpan>) {
    let sanitized: String = source
        .chars()
        .filter(|&c| !matches!(c, COLOR_OPEN | COLOR_SEP | COLOR_CLOSE))
        .collect();
    let normalized = sanitized.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<&str> = normalized.split('\n').collect();
    let mut out = Vec::with_capacity(lines.len());
    let mut i = 0;

    while i < lines.len() {
        let line = lines[i];
        let trimmed = line.trim_start();

        // 1. Fenced code blocks (` ``` ` / `~~~`) pass through verbatim.
        if let Some((fence_ch, fence_len)) = fence_marker(trimmed) {
            out.push(line.to_owned());
            i += 1;
            while i < lines.len() {
                let fline = lines[i];
                out.push(fline.to_owned());
                i += 1;
                if let Some((close_ch, close_len)) = fence_marker(fline.trim_start())
                    && close_ch == fence_ch
                    && close_len >= fence_len
                {
                    break;
                }
            }
            continue;
        }

        // 2. Native TikZ diagrams (`tikzcd`, explicit-coordinate `tikzpicture`),
        //    falling back verbatim when unsupported or malformed.
        if let Some((env, _)) = crate::diagram_prep::starts_tikz_env(trimmed) {
            if let Some((body, trailing, next_i)) =
                crate::diagram_prep::collect_env_lines(&lines, i, env)
            {
                if let Some(mut block) =
                    crate::diagram_prep::compile_env(env, &body, &|s| convert_math(s, 0))
                {
                    if !trailing.is_empty() {
                        block.push(' ');
                        block.push_str(&prepare_inline(trailing));
                    }
                    out.push(block);
                } else {
                    for &orig in &lines[i..next_i] {
                        out.push(orig.to_owned());
                    }
                }
                i = next_i;
                continue;
            }
            let end_tag = format!("\\end{{{env}}}");
            out.push(line.to_owned());
            i += 1;
            if !line.contains(&end_tag) {
                while i < lines.len() {
                    let eline = lines[i];
                    out.push(eline.to_owned());
                    i += 1;
                    if eline.contains(&end_tag) {
                        break;
                    }
                }
            }
            continue;
        }

        // 2b. Verbatim diagram environments (`circuitikz`).
        if let Some(env) = verbatim_begin_env(trimmed) {
            let end_tag = format!("\\end{{{env}}}");
            out.push(line.to_owned());
            i += 1;
            while i < lines.len() {
                let eline = lines[i];
                out.push(eline.to_owned());
                i += 1;
                if eline.contains(&end_tag) {
                    break;
                }
            }
            continue;
        }

        // 3. Page break / horizontal rule (`---`).
        let t = line.trim();
        if t.len() >= 3 && t.bytes().all(|b| b == b'-') {
            out.push("---".to_owned());
            i += 1;
            continue;
        }

        // 4. Multi-line display math blocks (`$$...$$` or `\[...\]`).
        if let Some((close_tok, start_rest)) = display_math_open(t) {
            if let Some(close_pos) = start_rest.find(close_tok) {
                let inner = &start_rest[..close_pos];
                let after = start_rest[close_pos + close_tok.len()..].trim();
                let mut rendered =
                    match crate::diagram_prep::try_convert_display(inner.trim(), &|s| {
                        convert_math(s, 0)
                    }) {
                        Ok(Some(diag)) => diag,
                        Ok(None) => convert_math(inner.trim(), 0),
                        Err(()) => {
                            if close_tok == "$$" {
                                format!("$${inner}$$")
                            } else {
                                format!("\\[{inner}\\]")
                            }
                        }
                    };
                if !after.is_empty() {
                    rendered.push(' ');
                    rendered.push_str(&prepare_inline(after));
                }
                out.push(rendered);
                i += 1;
                continue;
            }
            let start_i = i;
            let mut body = String::from(start_rest);
            let mut trailing = "";
            i += 1;
            while i < lines.len() {
                let mline = lines[i];
                if let Some(close_pos) = mline.find(close_tok) {
                    if !body.is_empty() {
                        body.push('\n');
                    }
                    body.push_str(&mline[..close_pos]);
                    trailing = mline[close_pos + close_tok.len()..].trim();
                    i += 1;
                    break;
                }
                if !body.is_empty() {
                    body.push('\n');
                }
                body.push_str(mline);
                i += 1;
            }
            match crate::diagram_prep::try_convert_display(body.trim(), &|s| convert_math(s, 0)) {
                Ok(Some(mut diag)) => {
                    if !trailing.is_empty() {
                        diag.push(' ');
                        diag.push_str(&prepare_inline(trailing));
                    }
                    out.push(diag);
                }
                Ok(None) => {
                    let mut rendered = convert_math(body.trim(), 0);
                    if !trailing.is_empty() {
                        rendered.push(' ');
                        rendered.push_str(&prepare_inline(trailing));
                    }
                    out.push(rendered);
                }
                Err(()) => {
                    for &orig in &lines[start_i..i] {
                        out.push(orig.to_owned());
                    }
                }
            }
            continue;
        }

        // 5. GFM Markdown pipe tables.
        if i + 1 < lines.len() && has_top_level_pipe(line) && is_gfm_separator(lines[i + 1]) {
            let header = split_pipe_row(line);
            let cols = header.len();
            if cols > 0 {
                let mut rows = vec![header];
                i += 2;
                while i < lines.len() {
                    let rline = lines[i];
                    if rline.trim().is_empty() || !has_top_level_pipe(rline) {
                        break;
                    }
                    let mut cells = split_pipe_row(rline);
                    cells.resize(cols, String::new());
                    cells.truncate(cols);
                    rows.push(cells);
                    i += 1;
                }
                out.push(format_gfm_table(&rows));
                continue;
            }
        }

        // 6. Regular line (strip ATX heading prefix `# ...`).
        let body = strip_atx_heading(line);
        out.push(prepare_inline(body));
        i += 1;
    }

    extract_color_spans(&out.join("\n"))
}

fn fence_marker(trimmed: &str) -> Option<(char, usize)> {
    let first = trimmed.chars().next()?;
    if first != '`' && first != '~' {
        return None;
    }
    let count = trimmed.chars().take_while(|&c| c == first).count();
    (count >= 3).then_some((first, count))
}

fn verbatim_begin_env(trimmed: &str) -> Option<&'static str> {
    trimmed
        .starts_with(r"\begin{circuitikz}")
        .then_some("circuitikz")
}

fn display_math_open(trimmed: &str) -> Option<(&'static str, &str)> {
    if let Some(rest) = trimmed.strip_prefix("$$") {
        return Some(("$$", rest));
    }
    if let Some(rest) = trimmed.strip_prefix("\\[") {
        return Some(("\\]", rest));
    }
    None
}

fn strip_atx_heading(line: &str) -> &str {
    let trimmed = line.trim_start();
    let hashes = trimmed.bytes().take_while(|&b| b == b'#').count();
    if (1..=6).contains(&hashes) {
        let rest = &trimmed[hashes..];
        if let Some(after) = rest.strip_prefix([' ', '\t']) {
            return after.trim_end();
        }
    }
    line
}

fn trailing_backslashes(s: &str) -> usize {
    s.bytes().rev().take_while(|&b| b == b'\\').count()
}

fn has_top_level_pipe(line: &str) -> bool {
    let chars: Vec<char> = line.chars().collect();
    let struct_pairs = pair_delims(&chars, '⟦', '⟧', true);
    let brace_pairs = pair_braces(&chars);
    let mut i = 0;
    let mut in_bt: usize = 0;
    while i < chars.len() {
        let c = chars[i];
        if in_bt == 0 {
            if c == '\\' {
                i += 2;
                continue;
            }
            if c == '⟦'
                && let Some(end) = struct_pairs[i]
            {
                i = end + 1;
                continue;
            }
            if c == '$'
                && chars.get(i + 1) == Some(&'$')
                && let Some(end) = find_str_end(&chars, i + 2, &['$', '$'])
            {
                i = end + 2;
                continue;
            }
            if let Some(end) = match_inline_dollar(&chars, &brace_pairs, i) {
                i = end + 1;
                continue;
            }
        }
        if c == '`' {
            let cnt = chars[i..].iter().take_while(|&&x| x == '`').count();
            if in_bt == 0 {
                in_bt = cnt;
            } else if cnt == in_bt {
                in_bt = 0;
            }
            i += cnt;
            continue;
        }
        if in_bt == 0 && c == '|' {
            return true;
        }
        i += 1;
    }
    false
}

fn is_gfm_separator(line: &str) -> bool {
    let cells = split_pipe_row(line);
    !cells.is_empty()
        && cells.iter().all(|cell| {
            let c = cell.trim();
            let c = c.strip_prefix(':').unwrap_or(c);
            let c = c.strip_suffix(':').unwrap_or(c);
            c.len() >= 3 && c.bytes().all(|b| b == b'-')
        })
}

fn split_pipe_row(line: &str) -> Vec<String> {
    let mut s = line.trim();
    if let Some(rest) = s.strip_prefix('|') {
        s = rest;
    }
    if let Some(rest) = s.strip_suffix('|')
        && trailing_backslashes(rest).is_multiple_of(2)
    {
        s = rest;
    }
    let chars: Vec<char> = s.chars().collect();
    let struct_pairs = pair_delims(&chars, '⟦', '⟧', true);
    let brace_pairs = pair_braces(&chars);
    let mut cells = Vec::new();
    let mut cur = String::new();
    let mut i = 0;
    let mut in_bt = 0usize;
    while i < chars.len() {
        let c = chars[i];
        if in_bt == 0 && c == '\\' {
            if let Some(&next) = chars.get(i + 1) {
                if next == '|' {
                    cur.push('|');
                } else {
                    cur.push('\\');
                    cur.push(next);
                }
                i += 2;
                continue;
            }
            cur.push('\\');
            i += 1;
            continue;
        }
        if c == '`' {
            let cnt = chars[i..].iter().take_while(|&&x| x == '`').count();
            if in_bt == 0 {
                in_bt = cnt;
            } else if cnt == in_bt {
                in_bt = 0;
            }
            for _ in 0..cnt {
                cur.push('`');
            }
            i += cnt;
            continue;
        }
        if in_bt == 0 {
            if c == '⟦'
                && let Some(end) = struct_pairs[i]
            {
                for &ch in &chars[i..=end] {
                    cur.push(ch);
                }
                i = end + 1;
                continue;
            }
            if c == '$'
                && chars.get(i + 1) == Some(&'$')
                && let Some(end) = find_str_end(&chars, i + 2, &['$', '$'])
            {
                for &ch in &chars[i..end + 2] {
                    cur.push(ch);
                }
                i = end + 2;
                continue;
            }
            if let Some(end) = match_inline_dollar(&chars, &brace_pairs, i) {
                for &ch in &chars[i..=end] {
                    cur.push(ch);
                }
                i = end + 1;
                continue;
            }
            if c == '|' {
                cells.push(cur.trim().to_owned());
                cur.clear();
                i += 1;
                continue;
            }
        }
        cur.push(c);
        i += 1;
    }
    cells.push(cur.trim().to_owned());
    cells
}

fn needs_table_quote(cell: &str) -> bool {
    if cell.contains('"') || cell.chars().any(char::is_control) {
        return true;
    }
    let mut stack = Vec::new();
    for c in cell.chars() {
        match c {
            '(' => stack.push(')'),
            '[' => stack.push(']'),
            '{' => stack.push('}'),
            '⟦' => stack.push('⟧'),
            ')' | ']' | '}' | '⟧' => {
                if stack.pop() != Some(c) {
                    return true;
                }
            }
            ';' | '|' if stack.is_empty() => return true,
            _ => {}
        }
    }
    !stack.is_empty()
}

fn escape_table_cell(cell: &str) -> String {
    let mut s = String::with_capacity(cell.len() + 2);
    s.push('"');
    for c in cell.chars() {
        if c == '\\' || c == '"' {
            s.push('\\');
        }
        s.push(c);
    }
    s.push('"');
    s
}

fn format_gfm_table(rows: &[Vec<String>]) -> String {
    let mut parts = vec!["──".to_owned()];
    for (r_idx, row) in rows.iter().enumerate() {
        let mut rendered_row = String::from("| ");
        for (c_idx, cell) in row.iter().enumerate() {
            if c_idx > 0 {
                rendered_row.push_str(" | ");
            }
            let converted = prepare_inline(cell.trim()).replace('\n', " ");
            if needs_table_quote(&converted) {
                rendered_row.push_str(&escape_table_cell(&converted));
            } else {
                rendered_row.push_str(&converted);
            }
        }
        rendered_row.push_str(" |");
        parts.push(rendered_row);
        if r_idx == 0 {
            parts.push("──".to_owned());
        }
    }
    parts.push("──".to_owned());
    format!("⟦ {} ⟧", parts.join(" ; "))
}

fn take_braced(chars: &[char], start: usize) -> Option<(String, usize)> {
    let mut i = start;
    while i < chars.len() && chars[i].is_whitespace() {
        i += 1;
    }
    if chars.get(i) != Some(&'{') {
        return None;
    }
    i += 1;
    let body_start = i;
    let mut depth = 1usize;
    while i < chars.len() {
        match chars[i] {
            '\\' if i + 1 < chars.len() => i += 2,
            '{' => {
                depth += 1;
                i += 1;
            }
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some((chars[body_start..i].iter().collect(), i + 1));
                }
                i += 1;
            }
            _ => i += 1,
        }
    }
    None
}

fn parse_textcolor_at(chars: &[char], start: usize) -> Option<(String, String, usize)> {
    const CMD: &[char] = &['\\', 't', 'e', 'x', 't', 'c', 'o', 'l', 'o', 'r'];
    if chars.len().saturating_sub(start) < CMD.len() || &chars[start..start + CMD.len()] != CMD {
        return None;
    }
    let after_cmd = start + CMD.len();
    if chars
        .get(after_cmd)
        .is_some_and(|c| c.is_ascii_alphabetic())
    {
        return None;
    }
    let (color, mid) = take_braced(chars, after_cmd)?;
    let (body, end) = take_braced(chars, mid)?;
    Some((color, body, end))
}

fn consume_optional_empty_braces(chars: &[char], pos: usize) -> usize {
    if chars.get(pos) == Some(&'{') && chars.get(pos + 1) == Some(&'}') {
        pos + 2
    } else {
        pos
    }
}

fn parse_prose_tex_cmd_at(chars: &[char], start: usize, depth: usize) -> Option<(String, usize)> {
    if chars.get(start) != Some(&'\\') {
        return None;
    }
    let cmd_start = start + 1;
    let mut cmd_end = cmd_start;
    while cmd_end < chars.len() && chars[cmd_end].is_ascii_alphabetic() {
        cmd_end += 1;
    }
    if cmd_end == cmd_start {
        return None;
    }
    let cmd: String = chars[cmd_start..cmd_end].iter().collect();
    match cmd.as_str() {
        "textunderscore" => Some((
            "_".to_owned(),
            consume_optional_empty_braces(chars, cmd_end),
        )),
        "textbackslash" => Some((
            "\\".to_owned(),
            consume_optional_empty_braces(chars, cmd_end),
        )),
        "textasciitilde" => Some((
            "~".to_owned(),
            consume_optional_empty_braces(chars, cmd_end),
        )),
        "textasciicircum" => Some((
            "^".to_owned(),
            consume_optional_empty_braces(chars, cmd_end),
        )),
        "textbf" | "textit" | "emph" | "textrm" | "textsf" | "text" | "mbox" | "hbox" => {
            let (body, end) = take_braced(chars, cmd_end)?;
            Some((prepare_inline_at(&body, depth + 1), end))
        }
        "texttt" => {
            let (body, end) = take_braced(chars, cmd_end)?;
            Some((convert_tex_text(&body, depth + 1), end))
        }
        _ => None,
    }
}

fn prepare_inline(line: &str) -> String {
    prepare_inline_at(line, 0)
}

fn prepare_inline_at(line: &str, depth: usize) -> String {
    if depth >= MAX_DEPTH {
        return line.to_owned();
    }
    let chars: Vec<char> = line.chars().collect();
    let struct_pairs = pair_delims(&chars, '⟦', '⟧', true);
    let paren_pairs = pair_delims(&chars, '(', ')', false);
    let brace_pairs = pair_braces(&chars);
    let mut out = String::with_capacity(line.len());
    let mut i = 0;

    while i < chars.len() {
        // Inline code spans stay verbatim.
        if chars[i] == '`' {
            let cnt = chars[i..].iter().take_while(|&&c| c == '`').count();
            if let Some(end) = find_closing_ticks(&chars, i + cnt, cnt) {
                for &c in &chars[i..end + cnt] {
                    out.push(c);
                }
                i = end + cnt;
                continue;
            }
            for _ in 0..cnt {
                out.push('`');
            }
            i += cnt;
            continue;
        }

        // Balanced `⟦ ... ⟧` Panache markup stays verbatim.
        if chars[i] == '⟦'
            && let Some(end) = struct_pairs[i]
        {
            for &c in &chars[i..=end] {
                out.push(c);
            }
            i = end + 1;
            continue;
        }

        // Markdown image `![alt](url)` stays verbatim.
        if chars[i] == '!'
            && chars.get(i + 1) == Some(&'[')
            && let Some(sq_end) = chars[i + 2..].iter().position(|&c| c == ']')
        {
            let after_sq = i + 2 + sq_end + 1;
            if chars.get(after_sq) == Some(&'(')
                && let Some(paren_end) = paren_pairs[after_sq]
            {
                for &c in &chars[i..=paren_end] {
                    out.push(c);
                }
                i = paren_end + 1;
                continue;
            }
        }

        // Inline `\textcolor{<color>}{<body>}` multi-pen markup.
        if chars[i] == '\\'
            && let Some((color_raw, body_raw, after)) = parse_textcolor_at(&chars, i)
        {
            let body = prepare_inline_at(&body_raw, depth + 1);
            wrap_color(&mut out, &color_raw, &body);
            i = after;
            continue;
        }

        // Prose LaTeX text wrappers and symbol commands (e.g. `\textbf{...}`, `\textunderscore`).
        if chars[i] == '\\'
            && let Some((rendered, after)) = parse_prose_tex_cmd_at(&chars, i, depth)
        {
            out.push_str(&rendered);
            i = after;
            continue;
        }

        // Inline `\(...\)` math.
        if chars[i] == '\\'
            && chars.get(i + 1) == Some(&'(')
            && let Some(end) = find_str_end(&chars, i + 2, &['\\', ')'])
        {
            let inner: String = chars[i + 2..end].iter().collect();
            out.push_str(&convert_math(inner.trim(), 0));
            i = end + 2;
            continue;
        }

        // Inline `\[...\]` math.
        if chars[i] == '\\'
            && chars.get(i + 1) == Some(&'[')
            && let Some(end) = find_str_end(&chars, i + 2, &['\\', ']'])
        {
            let inner: String = chars[i + 2..end].iter().collect();
            out.push_str(&convert_math(inner.trim(), 0));
            i = end + 2;
            continue;
        }

        // Preserve doubled backslashes (e.g. `\\server\share`, `| x\\ |`) so the second `\`
        // cannot falsely escape a following `$`, `*`, or `_`.
        if chars[i] == '\\' && chars.get(i + 1) == Some(&'\\') {
            out.push('\\');
            out.push('\\');
            i += 2;
            continue;
        }

        // Unescape LaTeX / Markdown text-mode escaped punctuation outside math and code.
        if chars[i] == '\\'
            && let Some(&esc @ ('$' | '_' | '%' | '&' | '#' | '{' | '}' | '*')) = chars.get(i + 1)
        {
            out.push(esc);
            i += 2;
            continue;
        }

        // Inline `$$...$$` display math.
        if chars[i] == '$'
            && chars.get(i + 1) == Some(&'$')
            && let Some(end) = find_str_end(&chars, i + 2, &['$', '$'])
        {
            let inner: String = chars[i + 2..end].iter().collect();
            out.push_str(&convert_math(inner.trim(), 0));
            i = end + 2;
            continue;
        }

        // Inline `$...$` math (skip currency pairs like `$5 and $10` or `$5,$10`).
        if let Some(end) = match_inline_dollar(&chars, &brace_pairs, i) {
            let inner: String = chars[i + 1..end].iter().collect();
            out.push_str(&convert_math(&inner, 0));
            i = end + 1;
            continue;
        }

        // Strip `**bold**` on same line.
        if chars[i] == '*'
            && chars.get(i + 1) == Some(&'*')
            && chars
                .get(i + 2)
                .is_some_and(|&c| c != ' ' && c != '\t' && c != '*')
            && let Some(end) = find_emphasis_end(&chars, &brace_pairs, i + 2, 2)
        {
            let inner: String = chars[i + 2..end].iter().collect();
            out.push_str(&prepare_inline_at(&inner, depth + 1));
            i = end + 2;
            continue;
        }

        // Strip symmetric `*italic*` (skip `2 * 3 * 4` and `a*b + c*d`).
        if chars[i] == '*'
            && (i == 0 || !chars[i - 1].is_ascii_alphanumeric())
            && chars
                .get(i + 1)
                .is_some_and(|&c| c != '*' && c != ' ' && c != '\t')
            && let Some(end) = find_emphasis_end(&chars, &brace_pairs, i + 1, 1)
            && chars
                .get(end + 1)
                .is_none_or(|&c| !c.is_ascii_alphanumeric())
        {
            let inner: String = chars[i + 1..end].iter().collect();
            out.push_str(&prepare_inline_at(&inner, depth + 1));
            i = end + 1;
            continue;
        }

        out.push(chars[i]);
        i += 1;
    }

    out
}

fn find_closing_ticks(chars: &[char], mut i: usize, count: usize) -> Option<usize> {
    while i < chars.len() {
        if chars[i] == '`' {
            let run = chars[i..].iter().take_while(|&&c| c == '`').count();
            if run == count {
                return Some(i);
            }
            i += run;
        } else {
            i += 1;
        }
    }
    None
}

fn pair_delims(chars: &[char], open: char, close: char, honor_quotes: bool) -> Vec<Option<usize>> {
    let mut pairs = vec![None; chars.len()];
    let mut stack = Vec::new();
    let mut quoted = false;
    let mut escaped = false;
    for (i, &c) in chars.iter().enumerate() {
        if honor_quotes && !stack.is_empty() {
            if quoted {
                if escaped {
                    escaped = false;
                } else if c == '\\' {
                    escaped = true;
                } else if c == '"' {
                    quoted = false;
                }
                continue;
            }
            if c == '"' {
                quoted = true;
                continue;
            }
        }
        if c == open {
            stack.push(i);
        } else if c == close
            && let Some(start) = stack.pop()
        {
            pairs[start] = Some(i);
        }
    }
    pairs
}

fn pair_braces(chars: &[char]) -> Vec<Option<usize>> {
    let mut pairs = vec![None; chars.len()];
    let mut stack = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '\\' {
            i += 2;
            continue;
        }
        if chars[i] == '{' {
            stack.push(i);
        } else if chars[i] == '}'
            && let Some(start) = stack.pop()
        {
            pairs[start] = Some(i);
        }
        i += 1;
    }
    pairs
}

fn find_str_end(chars: &[char], start: usize, needle: &[char]) -> Option<usize> {
    let skip_backslash = needle.first() == Some(&'\\');
    let mut i = start;
    while i + needle.len() <= chars.len() {
        if &chars[i..i + needle.len()] == needle {
            return Some(i);
        }
        if skip_backslash && chars[i] == '\\' {
            i += 2;
            continue;
        }
        i += 1;
    }
    None
}

fn find_single_dollar_end(
    chars: &[char],
    brace_pairs: &[Option<usize>],
    start: usize,
) -> Option<usize> {
    let mut i = start;
    while i < chars.len() {
        if chars[i] == '\\' {
            i += 2;
            continue;
        }
        if chars[i] == '{'
            && let Some(end) = brace_pairs[i]
        {
            i = end + 1;
            continue;
        }
        if chars[i] == '$' && chars.get(i + 1) != Some(&'$') {
            return Some(i);
        }
        i += 1;
    }
    None
}

fn match_inline_dollar(
    chars: &[char],
    brace_pairs: &[Option<usize>],
    dollar_idx: usize,
) -> Option<usize> {
    if chars.get(dollar_idx) != Some(&'$') || chars.get(dollar_idx + 1) == Some(&'$') {
        return None;
    }
    let &first = chars.get(dollar_idx + 1)?;
    if first == '$' || first.is_whitespace() {
        return None;
    }
    let end = find_single_dollar_end(chars, brace_pairs, dollar_idx + 1)?;
    if end <= dollar_idx + 1 {
        return None;
    }
    let last = chars[end - 1];
    if last.is_whitespace() {
        return None;
    }
    // Skip prose currency lists like `Save $5,$10` or `$5;$10`.
    if first.is_ascii_digit() && matches!(last, ',' | ';') {
        return None;
    }
    Some(end)
}

fn find_emphasis_end(
    chars: &[char],
    brace_pairs: &[Option<usize>],
    start: usize,
    width: usize,
) -> Option<usize> {
    let mut i = start;
    while i + width <= chars.len() {
        if chars[i] == '\\' {
            i += 2;
            continue;
        }
        if let Some(end) = match_inline_dollar(chars, brace_pairs, i) {
            i = end + 1;
            continue;
        }
        if width == 1 && chars[i] == '*' && chars.get(i + 1) == Some(&'*') {
            i += 2;
            continue;
        }
        if chars[i..i + width].iter().all(|&c| c == '*')
            && i > start
            && !matches!(chars[i - 1], ' ' | '\t')
            && (width == 2 || chars.get(i + 1) != Some(&'*'))
        {
            return Some(i);
        }
        i += 1;
    }
    None
}

fn convert_tex_text(tex: &str, depth: usize) -> String {
    if depth >= MAX_DEPTH {
        return tex.to_owned();
    }
    let chars: Vec<char> = tex.chars().collect();
    let brace_pairs = pair_braces(&chars);
    let square_pairs = pair_delims(&chars, '[', ']', false);
    let mut out = String::with_capacity(tex.len());
    let mut i = 0;

    while i < chars.len() {
        let c = chars[i];

        // Unwrap bare `{...}` groups in text mode.
        if c == '{' {
            if let Some(end) = brace_pairs[i] {
                let inner: String = chars[i + 1..end].iter().collect();
                out.push_str(&convert_tex_text(&inner, depth + 1));
                i = end + 1;
                continue;
            }
            out.push(c);
            i += 1;
            continue;
        }

        // Nested inline math `\(...\)`, `$$...$$`, `$...$` inside `\text{...}`.
        if c == '\\'
            && chars.get(i + 1) == Some(&'(')
            && let Some(end) = find_str_end(&chars, i + 2, &['\\', ')'])
        {
            let inner: String = chars[i + 2..end].iter().collect();
            out.push_str(&convert_math(inner.trim(), depth + 1));
            i = end + 2;
            continue;
        }
        if c == '$'
            && chars.get(i + 1) == Some(&'$')
            && let Some(end) = find_str_end(&chars, i + 2, &['$', '$'])
        {
            let inner: String = chars[i + 2..end].iter().collect();
            out.push_str(&convert_math(inner.trim(), depth + 1));
            i = end + 2;
            continue;
        }
        if let Some(end) = match_inline_dollar(&chars, &brace_pairs, i) {
            let inner: String = chars[i + 1..end].iter().collect();
            out.push_str(&convert_math(&inner, depth + 1));
            i = end + 1;
            continue;
        }

        if c == '\\' {
            let Some(&next_ch) = chars.get(i + 1) else {
                out.push('\\');
                i += 1;
                continue;
            };
            if !next_ch.is_ascii_alphabetic() {
                match next_ch {
                    ',' | ';' | ':' | ' ' => out.push(' '),
                    '!' => {}
                    '{' | '}' | '%' | '$' | '_' | '&' | '#' | '*' => out.push(next_ch),
                    _ => {
                        out.push('\\');
                        out.push(next_ch);
                    }
                }
                i += 2;
                continue;
            }
            let cmd_start = i + 1;
            let mut cmd_end = cmd_start;
            while cmd_end < chars.len() && chars[cmd_end].is_ascii_alphabetic() {
                cmd_end += 1;
            }
            let cmd: String = chars[cmd_start..cmd_end].iter().collect();
            i = cmd_end;
            match cmd.as_str() {
                "textcolor" => {
                    let (color_raw, mid) =
                        take_math_arg(&chars, &brace_pairs, &square_pairs, i, depth + 1);
                    let (body_raw, after) =
                        take_math_arg(&chars, &brace_pairs, &square_pairs, mid, depth + 1);
                    let inner = convert_tex_text(&body_raw, depth + 1);
                    wrap_color(&mut out, &color_raw, &inner);
                    i = after;
                }
                "text" | "textrm" | "textbf" | "textit" | "textsf" | "texttt" | "emph" | "mbox"
                | "hbox" => {
                    let (body_raw, after) =
                        take_math_arg(&chars, &brace_pairs, &square_pairs, i, depth + 1);
                    out.push_str(&convert_tex_text(&body_raw, depth + 1));
                    i = after;
                }
                "mathrm" | "mathbf" | "mathit" | "operatorname" | "mathsf" | "mathtt" => {
                    let (body_raw, after) =
                        take_math_arg(&chars, &brace_pairs, &square_pairs, i, depth + 1);
                    out.push_str(&convert_math(&body_raw, depth + 1));
                    i = after;
                }
                "textunderscore" => {
                    out.push('_');
                    i = consume_optional_empty_braces(&chars, i);
                }
                "textbackslash" | "backslash" => {
                    out.push('\\');
                    i = consume_optional_empty_braces(&chars, i);
                }
                "textasciitilde" => {
                    out.push('~');
                    i = consume_optional_empty_braces(&chars, i);
                }
                "textasciicircum" => {
                    out.push('^');
                    i = consume_optional_empty_braces(&chars, i);
                }
                _ => {
                    out.push('\\');
                    out.push_str(&cmd);
                }
            }
            continue;
        }

        out.push(c);
        i += 1;
    }

    out
}

fn convert_math(tex: &str, depth: usize) -> String {
    if depth >= MAX_DEPTH {
        return tex.to_owned();
    }
    let chars: Vec<char> = tex.chars().collect();
    let brace_pairs = pair_braces(&chars);
    let square_pairs = pair_delims(&chars, '[', ']', false);
    let mut out = String::with_capacity(tex.len());
    let mut i = 0;

    while i < chars.len() {
        let c = chars[i];

        // Unwrap bare `{...}` groups.
        if c == '{' {
            if let Some(end) = brace_pairs[i] {
                let inner: String = chars[i + 1..end].iter().collect();
                out.push_str(&convert_math(&inner, depth + 1));
                i = end + 1;
                continue;
            }
            out.push(c);
            i += 1;
            continue;
        }

        // Superscript / subscript (`^2` -> `^{2}`, `_{ij}` -> `_{ij}`).
        if c == '^' || c == '_' {
            let Some((arg_slice, next)) =
                take_math_arg_range(&chars, &brace_pairs, &square_pairs, i + 1, depth + 1)
            else {
                // Dangling `^` or `_` at EOF stays literal.
                out.push(c);
                i += 1;
                continue;
            };
            let arg: String = arg_slice.iter().collect();
            let inner = convert_math(&arg, depth + 1);
            out.push(c);
            out.push('{');
            out.push_str(&inner);
            out.push('}');
            i = next;
            continue;
        }

        if c == '\\' {
            let Some(&next_ch) = chars.get(i + 1) else {
                out.push('\\');
                i += 1;
                continue;
            };
            // Single-character escapes and spacing commands.
            if !next_ch.is_ascii_alphabetic() {
                match next_ch {
                    ',' | ';' | ':' | ' ' => out.push(' '),
                    '!' => {}
                    '{' | '}' | '%' | '$' | '_' | '&' | '#' => out.push(next_ch),
                    '\\' => out.push('\n'),
                    _ => {
                        out.push('\\');
                        out.push(next_ch);
                    }
                }
                i += 2;
                continue;
            }

            let cmd_start = i + 1;
            let mut cmd_end = cmd_start;
            while cmd_end < chars.len() && chars[cmd_end].is_ascii_alphabetic() {
                cmd_end += 1;
            }
            let cmd: String = chars[cmd_start..cmd_end].iter().collect();
            i = cmd_end;

            // Environments: `\begin{...}...\end{...}`
            if cmd == "begin"
                && let Some((env_slice, after_begin)) =
                    take_math_arg_range(&chars, &brace_pairs, &square_pairs, i, depth + 1)
            {
                let env: String = env_slice.iter().collect();
                let env = env.trim();
                let end_marker: Vec<char> = format!("\\end{{{env}}}").chars().collect();
                if let Some(end_pos) = find_str_end(&chars, after_begin, &end_marker) {
                    let body: String = chars[after_begin..end_pos].iter().collect();
                    out.push_str(&convert_env(env, &body, depth + 1));
                    i = end_pos + end_marker.len();
                    continue;
                }
                out.push_str("\\begin");
                for &ch in &chars[i..after_begin] {
                    out.push(ch);
                }
                i = after_begin;
                continue;
            }

            // Fractions.
            if matches!(cmd.as_str(), "frac" | "dfrac" | "tfrac" | "cfrac") {
                let (num_raw, after_num) =
                    take_math_arg(&chars, &brace_pairs, &square_pairs, i, depth + 1);
                let (den_raw, after_den) =
                    take_math_arg(&chars, &brace_pairs, &square_pairs, after_num, depth + 1);
                let num = convert_math(num_raw.trim(), depth + 1);
                let den = convert_math(den_raw.trim(), depth + 1);
                if out
                    .chars()
                    .last()
                    .is_some_and(|ch| ch.is_alphanumeric() || ch == ')' || ch == '}')
                {
                    out.push(' ');
                }
                out.push('(');
                out.push_str(&num);
                out.push_str(")/(");
                out.push_str(&den);
                out.push(')');
                i = after_den;
                let peek = skip_spaces(&chars, i);
                if chars
                    .get(peek)
                    .is_some_and(|&ch| ch.is_alphanumeric() || ch == '(')
                {
                    out.push(' ');
                }
                continue;
            }

            // Radicals: `\sqrt[n]{x}` or `\sqrt{x}`.
            if cmd == "sqrt" {
                let mut pos = skip_spaces(&chars, i);
                let mut index = None;
                if chars.get(pos) == Some(&'[')
                    && let Some(close) = square_pairs[pos]
                {
                    let idx_raw: String = chars[pos + 1..close].iter().collect();
                    index = Some(convert_math(idx_raw.trim(), depth + 1));
                    pos = skip_spaces(&chars, close + 1);
                }
                let (body_raw, after_body) =
                    take_math_arg(&chars, &brace_pairs, &square_pairs, pos, depth + 1);
                let body = convert_math(body_raw.trim(), depth + 1);
                out.push_str("\\sqrt");
                if let Some(idx) = index {
                    out.push('[');
                    out.push_str(&idx);
                    out.push(']');
                }
                out.push('{');
                out.push_str(&body);
                out.push('}');
                i = after_body;
                continue;
            }

            // Binomials.
            if matches!(cmd.as_str(), "binom" | "tbinom" | "dbinom") {
                let (n_raw, after_n) =
                    take_math_arg(&chars, &brace_pairs, &square_pairs, i, depth + 1);
                let (k_raw, after_k) =
                    take_math_arg(&chars, &brace_pairs, &square_pairs, after_n, depth + 1);
                let n = convert_math(n_raw.trim(), depth + 1);
                let k = convert_math(k_raw.trim(), depth + 1);
                out.push_str(&format!("⟦ binom: {n} ; {k} ⟧"));
                i = after_k;
                continue;
            }

            // Box & Cancel.
            if cmd == "boxed" {
                let (body_raw, after) =
                    take_math_arg(&chars, &brace_pairs, &square_pairs, i, depth + 1);
                out.push_str(&format!(
                    "⟦ box: {} ⟧",
                    convert_math(body_raw.trim(), depth + 1)
                ));
                i = after;
                continue;
            }
            if matches!(cmd.as_str(), "cancel" | "bcancel" | "xcancel") {
                let head = match cmd.as_str() {
                    "bcancel" => "cancel[back]",
                    "xcancel" => "cancel[cross]",
                    _ => "cancel",
                };
                let (body_raw, after) =
                    take_math_arg(&chars, &brace_pairs, &square_pairs, i, depth + 1);
                out.push_str(&format!(
                    "⟦ {head}: {} ⟧",
                    convert_math(body_raw.trim(), depth + 1)
                ));
                i = after;
                continue;
            }

            // Math alphabets.
            if matches!(cmd.as_str(), "mathbb" | "mathcal" | "mathscr" | "mathfrak") {
                let (body_raw, after) =
                    take_math_arg(&chars, &brace_pairs, &square_pairs, i, depth + 1);
                let resolved = if body_raw.contains('\\') {
                    convert_math(body_raw.trim(), depth + 1)
                } else {
                    body_raw
                };
                for ch in resolved.chars() {
                    out.push(map_math_alphabet(&cmd, ch));
                }
                i = after;
                continue;
            }

            // Text / upright font wrappers.
            if cmd == "textcolor" {
                let (color_raw, mid) =
                    take_math_arg(&chars, &brace_pairs, &square_pairs, i, depth + 1);
                let (body_raw, after) =
                    take_math_arg(&chars, &brace_pairs, &square_pairs, mid, depth + 1);
                let inner = convert_math(&body_raw, depth + 1);
                wrap_color(&mut out, &color_raw, &inner);
                i = after;
                continue;
            }
            if matches!(
                cmd.as_str(),
                "text"
                    | "textrm"
                    | "textbf"
                    | "textit"
                    | "textsf"
                    | "texttt"
                    | "emph"
                    | "mbox"
                    | "hbox"
            ) {
                let (body_raw, after) =
                    take_math_arg(&chars, &brace_pairs, &square_pairs, i, depth + 1);
                out.push_str(&convert_tex_text(&body_raw, depth + 1));
                i = after;
                continue;
            }
            if matches!(
                cmd.as_str(),
                "mathrm" | "mathbf" | "mathit" | "operatorname" | "mathsf" | "mathtt"
            ) {
                let (body_raw, after) =
                    take_math_arg(&chars, &brace_pairs, &square_pairs, i, depth + 1);
                out.push_str(&convert_math(&body_raw, depth + 1));
                i = after;
                continue;
            }

            // Combining accents.
            if let Some(mark) = accent_mark(&cmd) {
                let (body_raw, after) =
                    take_math_arg(&chars, &brace_pairs, &square_pairs, i, depth + 1);
                let inner = convert_math(body_raw.trim(), depth + 1);
                let mut inner_chars = inner.chars();
                if let (Some(only), None) = (inner_chars.next(), inner_chars.next())
                    && !only.is_whitespace()
                    && only != '('
                    && only != ')'
                {
                    out.push(only);
                    out.push(mark);
                } else {
                    out.push('(');
                    out.push_str(&inner);
                    out.push(')');
                    out.push(mark);
                }
                i = after;
                continue;
            }

            // Sizing delimiters `\left`, `\right`, `\middle`.
            if matches!(cmd.as_str(), "left" | "right" | "middle") {
                let pos = skip_spaces(&chars, i);
                if let Some(&dch) = chars.get(pos) {
                    if dch == '.' {
                        i = pos + 1;
                    } else if dch == '\\' {
                        let d_start = pos + 1;
                        let mut d_end = d_start;
                        while d_end < chars.len() && chars[d_end].is_ascii_alphabetic() {
                            d_end += 1;
                        }
                        if d_end == d_start {
                            if let Some(&sym) = chars.get(d_start) {
                                match sym {
                                    '|' => out.push('‖'),
                                    '{' | '}' => out.push(sym),
                                    _ => out.push(sym),
                                }
                                i = d_start + 1;
                            } else {
                                i = pos + 1;
                            }
                        } else {
                            let dcmd: String = chars[d_start..d_end].iter().collect();
                            out.push_str(delimiter_macro(&dcmd).unwrap_or(&dcmd));
                            i = d_end;
                        }
                    } else {
                        out.push(dch);
                        i = pos + 1;
                    }
                }
                continue;
            }

            // Spacing commands.
            if matches!(cmd.as_str(), "quad" | "qquad") {
                out.push(' ');
                continue;
            }
            if cmd == "backslash" {
                out.push('\\');
                continue;
            }
            if cmd == "textunderscore" {
                out.push('_');
                i = consume_optional_empty_braces(&chars, i);
                continue;
            }
            if cmd == "textbackslash" {
                out.push('\\');
                i = consume_optional_empty_braces(&chars, i);
                continue;
            }
            if cmd == "textasciitilde" {
                out.push('~');
                i = consume_optional_empty_braces(&chars, i);
                continue;
            }
            if cmd == "textasciicircum" {
                out.push('^');
                i = consume_optional_empty_braces(&chars, i);
                continue;
            }

            // Standard macros (Greek, big ops, relations, arrows, functions).
            if let Some(sym) = math_macro(&cmd) {
                if let Some(prev) = out.chars().last()
                    && prev.is_ascii_alphabetic()
                    && sym.starts_with(|ch: char| ch.is_ascii_alphabetic())
                {
                    out.push(' ');
                }
                out.push_str(sym);
                // Consume the single TeX macro-terminating space in `\alpha x` -> `αx`,
                // while preserving spacing for word macros (`\sin x`) and operators (`x \in R`).
                if sym.ends_with(|ch: char| ch.is_ascii_alphabetic())
                    && chars.get(i).is_some_and(|ch| ch.is_ascii_alphabetic())
                {
                    out.push(' ');
                } else if sym.chars().count() == 1
                    && sym
                        .chars()
                        .next()
                        .is_some_and(|ch| !ch.is_ascii() && ch.is_alphabetic())
                    && chars.get(i) == Some(&' ')
                    && chars.get(i + 1).is_some_and(|ch| ch.is_ascii_alphabetic())
                {
                    i += 1;
                }
                continue;
            }

            // Unknown macro: keep literal `\cmd` so nothing silently vanishes.
            out.push('\\');
            out.push_str(&cmd);
            continue;
        }

        out.push(c);
        i += 1;
    }

    out
}

fn convert_env(env: &str, body: &str, depth: usize) -> String {
    let header = match env {
        "matrix" | "smallmatrix" => Some("matrix:"),
        "pmatrix" => Some("pmatrix:"),
        "bmatrix" => Some("bmatrix:"),
        "Bmatrix" => Some("Bmatrix:"),
        "vmatrix" => Some("vmatrix:"),
        "Vmatrix" => Some("Vmatrix:"),
        "cases" | "dcases" => Some("cases:"),
        "rcases" => Some("rcases:"),
        _ => None,
    };
    let is_cases = matches!(env, "cases" | "dcases" | "rcases");
    let rows = split_env_rows(body);
    if let Some(head) = header {
        let mut rendered_rows = Vec::with_capacity(rows.len());
        for row in rows {
            let mut cells = split_env_cells(&row);
            if is_cases && cells.len() == 1 {
                cells.push(String::new());
            }
            let converted: Vec<String> = cells
                .into_iter()
                .map(|c| {
                    let v = convert_math(c.trim(), depth + 1).replace('\n', " ");
                    if v.is_empty() && is_cases {
                        "\"\"".to_owned()
                    } else if needs_table_quote(&v) || v.contains("  ") {
                        escape_table_cell(&v)
                    } else {
                        v
                    }
                })
                .collect();
            rendered_rows.push(converted.join("  "));
        }
        return format!("⟦ {head} {} ⟧", rendered_rows.join(" ; "));
    }
    if matches!(env, "aligned" | "align" | "align*" | "gathered" | "gather*") {
        return rows
            .into_iter()
            .map(|r| {
                convert_math(&split_env_cells(&r).join(" "), depth + 1)
                    .trim()
                    .to_owned()
            })
            .collect::<Vec<_>>()
            .join("\n");
    }
    convert_math(body.trim(), depth + 1)
}

fn split_env_rows(body: &str) -> Vec<String> {
    let chars: Vec<char> = body.chars().collect();
    let mut rows = Vec::new();
    let mut cur = String::new();
    let mut depth = 0usize;
    let mut i = 0;
    while i < chars.len() {
        if depth == 0 && chars[i] == '\\' && chars.get(i + 1) == Some(&'\\') {
            rows.push(cur.trim().to_owned());
            cur.clear();
            i += 2;
            continue;
        }
        if chars[i] == '\\'
            && let Some(&next) = chars.get(i + 1)
        {
            cur.push('\\');
            cur.push(next);
            i += 2;
            continue;
        }
        if chars[i] == '{' {
            depth += 1;
        } else if chars[i] == '}' {
            depth = depth.saturating_sub(1);
        }
        cur.push(chars[i]);
        i += 1;
    }
    let tail = cur.trim();
    if !tail.is_empty() || rows.is_empty() {
        rows.push(tail.to_owned());
    }
    rows
}

fn split_env_cells(row: &str) -> Vec<String> {
    let chars: Vec<char> = row.chars().collect();
    let mut cells = Vec::new();
    let mut cur = String::new();
    let mut depth = 0usize;
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '\\'
            && let Some(&next) = chars.get(i + 1)
        {
            cur.push('\\');
            cur.push(next);
            i += 2;
            continue;
        }
        if chars[i] == '{' {
            depth += 1;
        } else if chars[i] == '}' {
            depth = depth.saturating_sub(1);
        } else if depth == 0 && chars[i] == '&' {
            cells.push(cur.trim().to_owned());
            cur.clear();
            i += 1;
            continue;
        }
        cur.push(chars[i]);
        i += 1;
    }
    cells.push(cur.trim().to_owned());
    cells
}

fn skip_spaces(chars: &[char], mut i: usize) -> usize {
    while i < chars.len() && chars[i].is_whitespace() {
        i += 1;
    }
    i
}

fn is_unary_math_cmd(cmd: &str) -> bool {
    matches!(
        cmd,
        "mathbb"
            | "mathcal"
            | "mathscr"
            | "mathfrak"
            | "text"
            | "textrm"
            | "textbf"
            | "textit"
            | "textsf"
            | "texttt"
            | "emph"
            | "mbox"
            | "hbox"
            | "mathrm"
            | "mathbf"
            | "mathit"
            | "operatorname"
            | "mathsf"
            | "mathtt"
            | "hat"
            | "widehat"
            | "bar"
            | "overline"
            | "vec"
            | "overrightarrow"
            | "overleftarrow"
            | "dot"
            | "ddot"
            | "tilde"
            | "widetilde"
            | "sqrt"
            | "boxed"
            | "cancel"
            | "bcancel"
            | "xcancel"
    )
}

fn is_binary_math_cmd(cmd: &str) -> bool {
    matches!(
        cmd,
        "frac" | "dfrac" | "tfrac" | "cfrac" | "binom" | "tbinom" | "dbinom" | "textcolor"
    )
}

fn take_math_arg_range<'a>(
    chars: &'a [char],
    brace_pairs: &[Option<usize>],
    square_pairs: &[Option<usize>],
    start: usize,
    depth: usize,
) -> Option<(&'a [char], usize)> {
    let i = skip_spaces(chars, start);
    let &ch = chars.get(i)?;
    if ch == '{'
        && let Some(end) = brace_pairs[i]
    {
        return Some((&chars[i + 1..end], end + 1));
    }
    if ch == '\\' {
        let mut end = i + 1;
        while end < chars.len() && chars[end].is_ascii_alphabetic() {
            end += 1;
        }
        if end == i + 1 {
            end = (i + 2).min(chars.len());
            return Some((&chars[i..end], end));
        }
        if depth >= MAX_DEPTH {
            return Some((&chars[i..end], end));
        }
        let cmd: String = chars[i + 1..end].iter().collect();
        if is_unary_math_cmd(&cmd) {
            let mut arg_start = end;
            if cmd == "sqrt" {
                let pos = skip_spaces(chars, arg_start);
                if chars.get(pos) == Some(&'[')
                    && let Some(close) = square_pairs[pos]
                {
                    arg_start = close + 1;
                }
            }
            let after = take_math_arg_range(chars, brace_pairs, square_pairs, arg_start, depth + 1)
                .map_or(arg_start, |(_, next)| next);
            return Some((&chars[i..after], after));
        }
        if is_binary_math_cmd(&cmd) {
            let after_a = take_math_arg_range(chars, brace_pairs, square_pairs, end, depth + 1)
                .map_or(end, |(_, next)| next);
            let after_b = take_math_arg_range(chars, brace_pairs, square_pairs, after_a, depth + 1)
                .map_or(after_a, |(_, next)| next);
            return Some((&chars[i..after_b], after_b));
        }
        return Some((&chars[i..end], end));
    }
    Some((&chars[i..i + 1], i + 1))
}

fn take_math_arg(
    chars: &[char],
    brace_pairs: &[Option<usize>],
    square_pairs: &[Option<usize>],
    start: usize,
    depth: usize,
) -> (String, usize) {
    match take_math_arg_range(chars, brace_pairs, square_pairs, start, depth) {
        Some((slice, next)) => (slice.iter().collect(), next),
        None => (String::new(), skip_spaces(chars, start)),
    }
}

fn map_math_alphabet(style: &str, ch: char) -> char {
    match style {
        "mathbb" => match ch {
            'C' => 'ℂ',
            'H' => 'ℍ',
            'N' => 'ℕ',
            'P' => 'ℙ',
            'Q' => 'ℚ',
            'R' => 'ℝ',
            'Z' => 'ℤ',
            'A'..='Z' => char::from_u32(0x1D538 + (ch as u32 - 'A' as u32)).unwrap_or(ch),
            _ => ch,
        },
        "mathcal" | "mathscr" => match ch {
            'B' => 'ℬ',
            'E' => 'ℰ',
            'F' => 'ℱ',
            'H' => 'ℋ',
            'I' => 'ℐ',
            'L' => 'ℒ',
            'M' => 'ℳ',
            'R' => 'ℛ',
            'A'..='Z' => char::from_u32(0x1D49C + (ch as u32 - 'A' as u32)).unwrap_or(ch),
            _ => ch,
        },
        "mathfrak" => match ch {
            'C' => 'ℭ',
            'H' => 'ℌ',
            'I' => 'ℑ',
            'R' => 'ℜ',
            'Z' => 'ℨ',
            'A'..='Z' => char::from_u32(0x1D504 + (ch as u32 - 'A' as u32)).unwrap_or(ch),
            'a'..='z' => char::from_u32(0x1D51E + (ch as u32 - 'a' as u32)).unwrap_or(ch),
            _ => ch,
        },
        _ => ch,
    }
}

fn accent_mark(cmd: &str) -> Option<char> {
    match cmd {
        "hat" | "widehat" => Some('\u{0302}'),
        "bar" => Some('\u{0304}'),
        "overline" => Some('\u{0305}'),
        "vec" | "overrightarrow" => Some('\u{20d7}'),
        "overleftarrow" => Some('\u{20d6}'),
        "dot" => Some('\u{0307}'),
        "ddot" => Some('\u{0308}'),
        "tilde" | "widetilde" => Some('\u{0303}'),
        _ => None,
    }
}

fn delimiter_macro(cmd: &str) -> Option<&'static str> {
    match cmd {
        "langle" => Some("⟨"),
        "rangle" => Some("⟩"),
        "lceil" => Some("⌈"),
        "rceil" => Some("⌉"),
        "lfloor" => Some("⌊"),
        "rfloor" => Some("⌋"),
        "lbrace" => Some("{"),
        "rbrace" => Some("}"),
        "vert" => Some("|"),
        "Vert" => Some("‖"),
        _ => None,
    }
}

fn math_macro(cmd: &str) -> Option<&'static str> {
    Some(match cmd {
        // Greek lowercase
        "alpha" => "α",
        "beta" => "β",
        "gamma" => "γ",
        "delta" => "δ",
        "epsilon" | "varepsilon" => "ε",
        "zeta" => "ζ",
        "eta" => "η",
        "theta" => "θ",
        "vartheta" => "ϑ",
        "iota" => "ι",
        "kappa" => "κ",
        "lambda" => "λ",
        "mu" => "μ",
        "nu" => "ν",
        "xi" => "ξ",
        "omicron" => "ο",
        "pi" => "π",
        "varpi" => "ϖ",
        "rho" | "varrho" => "ρ",
        "sigma" => "σ",
        "varsigma" => "ς",
        "tau" => "τ",
        "upsilon" => "υ",
        "phi" => "φ",
        "varphi" => "ϕ",
        "chi" => "χ",
        "psi" => "ψ",
        "omega" => "ω",
        // Greek uppercase
        "Gamma" => "Γ",
        "Delta" => "Δ",
        "Theta" => "Θ",
        "Lambda" => "Λ",
        "Xi" => "Ξ",
        "Pi" => "Π",
        "Sigma" => "Σ",
        "Upsilon" => "Υ",
        "Phi" => "Φ",
        "Psi" => "Ψ",
        "Omega" => "Ω",
        // Big operators
        "sum" => "∑",
        "prod" => "∏",
        "coprod" => "∐",
        "int" => "∫",
        "iint" => "∬",
        "iiint" => "∭",
        "oint" => "∮",
        // Calculus / sets / logic / operators
        "partial" => "∂",
        "nabla" => "∇",
        "infty" => "∞",
        "aleph" => "ℵ",
        "hbar" => "ℏ",
        "ell" => "ℓ",
        "emptyset" | "varnothing" => "∅",
        "pm" => "±",
        "mp" => "∓",
        "times" => "×",
        "div" => "÷",
        "cdot" => "·",
        "cdots" => "⋯",
        "ldots" | "dots" => "…",
        "oplus" => "⊕",
        "otimes" => "⊗",
        "odot" => "⊙",
        "le" | "leq" => "≤",
        "ge" | "geq" => "≥",
        "ne" | "neq" => "≠",
        "approx" => "≈",
        "equiv" => "≡",
        "sim" => "∼",
        "simeq" => "≃",
        "cong" => "≅",
        "propto" => "∝",
        "subset" => "⊂",
        "supset" => "⊃",
        "subseteq" => "⊆",
        "supseteq" => "⊇",
        "in" => "∈",
        "notin" => "∉",
        "cup" => "∪",
        "cap" => "∩",
        "forall" => "∀",
        "exists" => "∃",
        "neg" | "lnot" => "¬",
        "land" | "wedge" => "∧",
        "lor" | "vee" => "∨",
        "perp" => "⊥",
        "parallel" => "∥",
        "angle" => "∠",
        "triangle" => "△",
        "degree" => "°",
        "prime" => "′",
        // Arrows
        "to" | "rightarrow" => "→",
        "leftarrow" | "gets" => "←",
        "leftrightarrow" => "↔",
        "Rightarrow" | "implies" => "⇒",
        "Leftarrow" => "⇐",
        "Leftrightarrow" | "iff" => "⇔",
        "mapsto" => "↦",
        "longrightarrow" => "⟶",
        "Longrightarrow" => "⟹",
        "Longleftrightarrow" => "⟺",
        // Standard functions
        "sin" => "sin",
        "cos" => "cos",
        "tan" => "tan",
        "cot" => "cot",
        "sec" => "sec",
        "csc" => "csc",
        "arcsin" => "arcsin",
        "arccos" => "arccos",
        "arctan" => "arctan",
        "sinh" => "sinh",
        "cosh" => "cosh",
        "tanh" => "tanh",
        "ln" => "ln",
        "log" => "log",
        "exp" => "exp",
        "lim" => "lim",
        "max" => "max",
        "min" => "min",
        "sup" => "sup",
        "inf" => "inf",
        "det" => "det",
        "dim" => "dim",
        "ker" => "ker",
        "gcd" => "gcd",
        "deg" => "deg",
        "arg" => "arg",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::{prepare, prepare_with_colors};

    #[test]
    fn strips_math_delimiters_and_converts_scripts_fractions_radicals_and_alphabets() {
        assert_eq!(prepare("实验公式：$E = mc^2$"), "实验公式：E = mc^{2}");
        assert_eq!(
            prepare(r"$$\frac{U}{I} = R, \quad x \in \mathbb{R}$$"),
            "(U)/(I) = R,   x ∈ ℝ"
        );
        assert_eq!(prepare(r"$k\frac{a}{b}c$"), "k (a)/(b) c");
        assert_eq!(
            prepare(r"$\sqrt[3]{x^2 + y_i} + \binom{n}{k} + \boxed{z} + \cancel{t}$"),
            r"\sqrt[3]{x^{2} + y_{i}} + ⟦ binom: n ; k ⟧ + ⟦ box: z ⟧ + ⟦ cancel: t ⟧"
        );
        assert_eq!(
            prepare(r"$\mathcal{L}, \mathfrak{g}, \vec{F}, \bar{x}$"),
            "ℒ, 𝔤, F\u{20d7}, x\u{0304}"
        );
        assert_eq!(prepare(r"$\alpha x$"), "αx");
        assert_eq!(prepare(r"$\sin x$"), "sin x");
    }

    #[test]
    fn converts_gfm_tables_and_matrices_while_preserving_code_and_prose_currency() {
        let md = "\
## 欧姆定律

这是 **重要** 的 *实验*，费用 $5 and $10，运算 2 * 3 * 4。

| U | I |
|---|---|
| 2 | 1 |
| 4 | 2 |

```latex
$E = mc^2$
```
⟦ ── ; | A | B | ; ── ; | 1 | 2 | ; ── ⟧
";
        let out = prepare(md);
        assert!(out.starts_with("欧姆定律\n"));
        assert!(out.contains("这是 重要 的 实验，费用 $5 and $10，运算 2 * 3 * 4。"));
        assert!(out.contains("⟦ ── ; | U | I | ; ── ; | 2 | 1 | ; | 4 | 2 | ; ── ⟧"));
        assert!(out.contains("```latex\n$E = mc^2$\n```"));
        assert!(out.contains("⟦ ── ; | A | B | ; ── ; | 1 | 2 | ; ── ⟧"));

        let mat = prepare(r"$$\begin{pmatrix} a & b \\ c & d \end{pmatrix}$$");
        assert_eq!(mat, "⟦ pmatrix: a  b ; c  d ⟧");
    }

    #[test]
    fn audit_regression_cases_and_linear_unclosed_delims() {
        use std::time::Instant;

        // High #1: Deep unbraced command chains must not overflow the stack.
        let deep_hat = format!("${}$", "^".to_owned() + &"\\hat".repeat(200) + "x");
        let _ = prepare(&deep_hat);
        let deep_frac = format!("${} a b$", "\\frac".repeat(120));
        let _ = prepare(&deep_frac);

        // Medium #5: 20k unclosed delimiters finish quickly (O(N)).
        let t0 = Instant::now();
        let unclosed_struct = "⟦".repeat(20_000);
        assert_eq!(prepare(&unclosed_struct).len(), unclosed_struct.len());
        let unclosed_braces = format!("${}$", "{".repeat(20_000));
        assert_eq!(prepare(&unclosed_braces).len(), 20_000);
        assert!(
            t0.elapsed().as_millis() < 500,
            "unclosed scan too slow: {:?}",
            t0.elapsed()
        );

        // Medium #2: GFM currency columns and trailing `\\|` vs `\|`.
        let cur_tbl = "| Item | Cost |\n|---|---|\n| $5 | $10 |\n";
        assert_eq!(
            prepare(cur_tbl),
            "⟦ ── ; | Item | Cost | ; ── ; | $5 | $10 | ; ── ⟧\n"
        );
        let bs_tbl = "| A | B |\n|---|---|\n| x\\\\| y |\n";
        assert!(prepare(bs_tbl).contains("| x\\\\ | y |"));
        let esc_tbl = "| A | B |\n|---|---|\n| a\\|b | c |\n";
        assert!(prepare(esc_tbl).contains(r#"| "a|b" | c |"#));

        // Medium #3: Interior `"` and mismatched closing bracket get quoted.
        let q_tbl = "| A | B |\n|---|---|\n| say \"hi\" | [0, 1) |\n";
        let q_out = prepare(q_tbl);
        assert!(q_out.contains(r#""say \"hi\"""#), "q_out={q_out}");
        assert!(q_out.contains(r#""[0, 1)""#), "q_out={q_out}");

        // Low #6 & #7: edge cases.
        assert_eq!(prepare("Save $5,$10 or $5;$10"), "Save $5,$10 or $5;$10");
        assert_eq!(prepare("a*b + c*d"), "a*b + c*d");
        assert_eq!(prepare("*a **b** c*"), "a b c");
        assert_eq!(prepare("$x^$"), "x^");
        assert_eq!(prepare("$y_$"), "y_");
        assert_eq!(prepare(r"$\begin{matrix} a$"), r"\begin{matrix} a");
        assert_eq!(
            prepare(r"$\begin{cases} a \\ b \end{cases}$"),
            r#"⟦ cases: a  "" ; b  "" ⟧"#
        );
        assert_eq!(prepare(r"$\mathbb{\text{R}}$"), "ℝ");
        assert_eq!(
            prepare(r"$\bcancel{x} + \xcancel{y}$"),
            "⟦ cancel[back]: x ⟧ + ⟦ cancel[cross]: y ⟧"
        );
        assert_eq!(prepare(r"$x^\bcancel y$"), "x^{⟦ cancel[back]: y ⟧}");

        // PR #25 audit regressions: bounded \textcolor recursion, unbraced math arg, exact-span order, unclosed brace.
        let deep_color = format!("{}ok{}", "\\textcolor{red}{".repeat(120), "}".repeat(120));
        assert!(prepare_with_colors(&deep_color).0.contains("ok"));
        let (unbraced_clean, unbraced_spans) = prepare_with_colors(r"$x^\textcolor{red}{2}$");
        assert_eq!(unbraced_clean, "x^{2}");
        assert_eq!(unbraced_spans.len(), 1);
        assert_eq!(unbraced_spans[0].rgb, [200, 35, 45]);
        let (exact_clean, exact_spans) =
            prepare_with_colors(r"\textcolor{red}{\textcolor{blue}{y}}");
        assert_eq!(exact_clean, "y");
        assert_eq!(exact_spans.len(), 2);
        assert_eq!(exact_spans[0].rgb, [29, 95, 167]);
        assert_eq!(exact_spans[1].rgb, [200, 35, 45]);
        let (unclosed_clean, unclosed_spans) = prepare_with_colors(r"\textcolor{red}{abc");
        assert_eq!(unclosed_clean, r"\textcolor{red}{abc");
        assert!(unclosed_spans.is_empty());
    }

    #[test]
    fn tikz_diagrams_compile_and_fallback_verbatim() {
        let md = r#"前置说明

\begin{tikzcd}[row sep=small]
A \rar["f"] \dar["\alpha"'] & B \dar["\beta", two heads] \\
C \rar["g", dashed] & D
\end{tikzcd} 注释

$$
\begin{tikzpicture}[scale=1.5]
\node (a) at (0,0) {$q_0$};
\node (b) at (2,0) {End};
\draw[->] (a) edge[bend left=25] node[above] {$0$} (b);
\end{tikzpicture}
$$

\[\begin{tikzcd}[bad opt] A \rar & B \end{tikzcd}\]

\begin{circuitikz}
\draw (0,0) to[R] (2,0);
\end{circuitikz}
"#;
        let out = prepare(md);
        assert!(out.contains("⟦ diagram: {\"grid\":[0.9,2.4]"), "out={out}");
        assert!(out.contains("α") && out.contains("β"), "out={out}");
        assert!(out.contains(" 注释\n"), "out={out}");
        assert!(out.contains("\"bend\":25"), "out={out}");
        assert!(out.contains("\"End\""), "out={out}");
        assert!(
            out.contains(r"\[\begin{tikzcd}[bad opt] A \rar & B \end{tikzcd}\]"),
            "out={out}"
        );
        assert!(
            out.contains("\\begin{circuitikz}\n\\draw (0,0) to[R] (2,0);\n\\end{circuitikz}"),
            "out={out}"
        );

        let malformed = r#"\begin{tikzcd}
\begin{matrix} a
\end{tikzcd}

$E = mc^2$"#;
        let malformed_out = prepare(malformed);
        assert!(
            malformed_out.contains(r"\begin{matrix} a"),
            "malformed_out={malformed_out}"
        );
        assert!(
            malformed_out.contains("E = mc^{2}"),
            "malformed_out={malformed_out}"
        );

        let colored = r#"\begin{tikzcd}
\textcolor{red}{A} \rar & B
\end{tikzcd}"#;
        let (colored_out, colored_spans) = prepare_with_colors(colored);
        assert!(
            colored_out.contains(r"\begin{tikzcd}"),
            "colored_out={colored_out}"
        );
        assert!(
            colored_out.contains(r"\textcolor{red}{A}"),
            "colored_out={colored_out}"
        );
        assert!(colored_spans.is_empty(), "colored_spans={colored_spans:?}");

        let commented = r#"$$ \begin{tikzcd} A \rar["f"] & B \end{tikzcd} % note $$"#;
        let commented_out = prepare(commented);
        assert!(
            commented_out.starts_with("⟦ diagram: "),
            "commented_out={commented_out}"
        );
        assert!(
            !commented_out.contains("note"),
            "commented_out={commented_out}"
        );

        // Audit Medium-1: single-line malformed env must not swallow following lines.
        let one_line_bad = "\\begin{tikzcd}\\begin{matrix} a \\end{tikzcd}\n\n$E = mc^2$";
        let one_line_out = prepare(one_line_bad);
        assert!(
            one_line_out.contains(r"\begin{tikzcd}\begin{matrix} a \end{tikzcd}"),
            "one_line_out={one_line_out}"
        );
        assert!(
            one_line_out.contains("E = mc^{2}"),
            "one_line_out={one_line_out}"
        );

        // Audit Low-3: outer \textcolor wrapping tikzcd inside display math keeps source verbatim.
        let outer_colored = r#"$$\textcolor{red}{\begin{tikzcd} A \rar & B \end{tikzcd}}$$"#;
        let (outer_out, _) = prepare_with_colors(outer_colored);
        assert!(
            outer_out.contains(r"\begin{tikzcd}"),
            "outer_out={outer_out}"
        );

        // Audit Low-5: multi-diagram + math inside display block.
        let multi_disp = r#"$$\begin{tikzcd} A \rar & B \end{tikzcd} + \begin{tikzcd} C \rar & D \end{tikzcd}$$"#;
        let multi_out = prepare(multi_disp);
        assert_eq!(
            multi_out.matches("⟦ diagram: ").count(),
            2,
            "multi_out={multi_out}"
        );
    }

    #[test]
    fn text_mode_latex_escapes_and_text_boxes() {
        // Prose escaped punctuation and doubled backslashes.
        assert_eq!(
            prepare(r"PEN\_3, 98.5\%, CAD \& CAM, \#1, \$5, \{a, b\}, 2 \* 3, *a \* b*"),
            "PEN_3, 98.5%, CAD & CAM, #1, $5, {a, b}, 2 * 3, a * b"
        );
        assert_eq!(prepare(r"\\$x^2$"), r"\\x^{2}");
        assert_eq!(prepare(r"\\*bold*"), r"\\bold");
        assert_eq!(prepare(r"C:\text\foo"), r"C:\text\foo");
        assert_eq!(prepare(r"`PEN\_3`"), r"`PEN\_3`");
        assert_eq!(prepare("```\nPEN\\_3\n```"), "```\nPEN\\_3\n```");

        // Prose \textcolor + text wrappers + symbol commands.
        let (col_clean, col_spans) = prepare_with_colors(r"\textcolor{blue}{蓝色图层：PEN\_3}");
        assert_eq!(col_clean, "蓝色图层：PEN_3");
        assert_eq!(col_spans.len(), 1);
        assert_eq!(col_spans[0].rgb, [29, 95, 167]);
        assert_eq!(
            prepare(
                r"\textbf{重点} \textit{斜} \emph{强} \textrm{正} \textsf{无} \text{本} \mbox{盒} \hbox{H}"
            ),
            "重点 斜 强 正 无 本 盒 H"
        );
        assert_eq!(prepare(r"\texttt{a\_b * c}"), "a_b * c");
        assert_eq!(
            prepare(r"\textunderscore{} \textbackslash{} \textasciitilde{} \textasciicircum{}"),
            "_ \\ ~ ^"
        );
        assert_eq!(
            prepare(r"\textunderscore x \textbackslash y \textasciitilde z \textasciicircum w"),
            "_ x \\ y ~ z ^ w"
        );

        // GFM table cells with escaped punctuation and braces.
        let tbl = "| Layer | Ratio |\n|---|---|\n| PEN\\_1 | 98.5\\% \\{1, 2\\} |\n";
        assert_eq!(
            prepare(tbl),
            "⟦ ── ; | Layer | Ratio | ; ── ; | PEN_1 | 98.5% {1, 2} | ; ── ⟧\n"
        );

        // Math \text* / \mbox boxes, nested math, unclosed $, symbol commands, and escaped braces in cases.
        assert_eq!(
            prepare(r"$\text{PEN\_3: 98.5\%} + x_{\text{max\_1}}$"),
            "PEN_3: 98.5% + x_{max_1}"
        );
        assert_eq!(prepare(r"$\text{当 $x^2 > 0$ 时}$"), "当 x^{2} > 0 时");
        assert_eq!(prepare(r"$\text{cost $5}$"), "cost $5");
        assert_eq!(prepare(r"$\textbf{F} = m\textbf{a}$"), "F = ma");
        assert_eq!(
            prepare(
                r"$\text{a \textunderscore{} b \textbackslash{} c \textasciitilde{} \textasciicircum{}}$"
            ),
            "a _ b \\ c ~ ^"
        );
        assert_eq!(
            prepare(r"$a \textunderscore b + \textbackslash + \textasciitilde + \textasciicircum$"),
            "a _ b + \\ + ~ + ^"
        );
        assert_eq!(
            prepare(r"$\begin{cases} \{a & \text{if } x > 0 \\ b & \text{otherwise} \end{cases}$"),
            r#"⟦ cases: "{a"  "if  x > 0" ; b  otherwise ⟧"#
        );
        let deep_bf = format!("{}ok{}", "\\textbf{".repeat(120), "}".repeat(120));
        assert!(prepare(&deep_bf).contains("ok"));

        // Round 13 audit Low-1/Low-5 regressions.
        assert_eq!(
            prepare(r"$$\begin{aligned} \text{A \& B} &= 1 \end{aligned}$$"),
            "A & B = 1"
        );
        assert_eq!(prepare(r"\\textbf{foo}"), r"\\textbf{foo}");
        assert_eq!(prepare(r"\\(x^2\)"), r"\\(x^2\)");
        assert_eq!(
            prepare(r"$\begin{cases} {a \\ b} & 1 \\ c & 2 \end{cases}$"),
            r#"⟦ cases: "a   b"  1 ; c  2 ⟧"#
        );
    }
}
