//! Zero-dependency Markdown & LaTeX preprocessor for `panache-plot`.
//!
//! Converts common Markdown structure (ATX headings, emphasis, GFM pipe tables,
//! fenced code blocks, page breaks) and inline/display LaTeX math (`$...$`,
//! `$$...$$`, `\(...\)`, `\[...\]`, scripts, `\frac`, `\sqrt`, `\binom`,
//! `\boxed`, `\cancel`, math alphabets, accents, matrices/cases, Greek & math
//! macros) into Panache's native engine notation.

const MAX_DEPTH: usize = 24;

pub(super) fn prepare(source: &str) -> String {
    let normalized = source.replace("\r\n", "\n").replace('\r', "\n");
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

        // 2. Verbatim diagram environments (`circuitikz`, `tikzcd`).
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
                let mut rendered = convert_math(inner.trim(), 0);
                if !after.is_empty() {
                    rendered.push(' ');
                    rendered.push_str(&prepare_inline(after));
                }
                out.push(rendered);
                i += 1;
                continue;
            }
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
            let mut rendered = convert_math(body.trim(), 0);
            if !trailing.is_empty() {
                rendered.push(' ');
                rendered.push_str(&prepare_inline(trailing));
            }
            out.push(rendered);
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

    out.join("\n")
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
    for env in ["circuitikz", "tikzcd"] {
        let prefix = format!("\\begin{{{env}}}");
        if trimmed.starts_with(&prefix) {
            return Some(env);
        }
    }
    None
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

fn has_top_level_pipe(line: &str) -> bool {
    let chars: Vec<char> = line.chars().collect();
    let mut i = 0;
    let mut in_bt: usize = 0;
    let mut brace_depth: usize = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '\\' && in_bt == 0 {
            i += 2;
            continue;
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
        if in_bt == 0 {
            match c {
                '⟦' => brace_depth += 1,
                '⟧' => brace_depth = brace_depth.saturating_sub(1),
                '|' if brace_depth == 0 => return true,
                _ => {}
            }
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
        && !rest.ends_with('\\')
    {
        s = rest;
    }
    let chars: Vec<char> = s.chars().collect();
    let mut cells = Vec::new();
    let mut cur = String::new();
    let mut i = 0;
    let mut in_bt = 0usize;
    let mut in_math = false;
    let mut in_struct = 0usize;
    while i < chars.len() {
        let c = chars[i];
        if c == '\\' && i + 1 < chars.len() && chars[i + 1] == '|' && in_bt == 0 {
            cur.push('|');
            i += 2;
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
            if c == '⟦' {
                in_struct += 1;
            } else if c == '⟧' {
                in_struct = in_struct.saturating_sub(1);
            } else if c == '$' && (i == 0 || chars[i - 1] != '\\') {
                in_math = !in_math;
            } else if c == '|' && !in_math && in_struct == 0 {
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
    let trimmed = cell.trim();
    if trimmed.starts_with('"') || trimmed.ends_with('"') {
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
                if stack.last() == Some(&c) {
                    stack.pop();
                }
            }
            ';' | '|' if stack.is_empty() => return true,
            _ => {}
        }
    }
    false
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
            let converted = prepare_inline(cell.trim());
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

fn prepare_inline(line: &str) -> String {
    let chars: Vec<char> = line.chars().collect();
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
            && let Some(end) = find_matching(&chars, i, '⟦', '⟧')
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
                && let Some(paren_end) = find_matching(&chars, after_sq, '(', ')')
            {
                for &c in &chars[i..=paren_end] {
                    out.push(c);
                }
                i = paren_end + 1;
                continue;
            }
        }

        // Escaped `\$` in prose.
        if chars[i] == '\\' && chars.get(i + 1) == Some(&'$') {
            out.push('$');
            i += 2;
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

        // Inline `$...$` math (skip currency pairs like `$5 and $10`).
        if chars[i] == '$'
            && chars.get(i + 1).is_some_and(|&c| c != '$')
            && let Some(end) = find_single_dollar_end(&chars, i + 1)
        {
            let inner: String = chars[i + 1..end].iter().collect();
            if !inner.is_empty() && !inner.starts_with([' ', '\t']) && !inner.ends_with([' ', '\t'])
            {
                out.push_str(&convert_math(&inner, 0));
                i = end + 1;
                continue;
            }
        }

        // Strip `**bold**` on same line.
        if chars[i] == '*'
            && chars.get(i + 1) == Some(&'*')
            && chars
                .get(i + 2)
                .is_some_and(|&c| c != ' ' && c != '\t' && c != '*')
            && let Some(end) = find_emphasis_end(&chars, i + 2, 2)
        {
            let inner: String = chars[i + 2..end].iter().collect();
            out.push_str(&prepare_inline(&inner));
            i = end + 2;
            continue;
        }

        // Strip symmetric `*italic*` (skip `2 * 3 * 4`).
        if chars[i] == '*'
            && chars
                .get(i + 1)
                .is_some_and(|&c| c != '*' && c != ' ' && c != '\t')
            && let Some(end) = find_emphasis_end(&chars, i + 1, 1)
        {
            let inner: String = chars[i + 1..end].iter().collect();
            out.push_str(&prepare_inline(&inner));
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

fn find_matching(chars: &[char], start: usize, open: char, close: char) -> Option<usize> {
    let mut depth = 0usize;
    let mut i = start;
    let mut quoted = false;
    let mut escaped = false;
    while i < chars.len() {
        let c = chars[i];
        if open == '⟦' && depth > 0 {
            if quoted {
                if escaped {
                    escaped = false;
                } else if c == '\\' {
                    escaped = true;
                } else if c == '"' {
                    quoted = false;
                }
                i += 1;
                continue;
            }
            if c == '"' {
                quoted = true;
                i += 1;
                continue;
            }
        }
        if c == open {
            depth += 1;
        } else if c == close {
            depth -= 1;
            if depth == 0 {
                return Some(i);
            }
        }
        i += 1;
    }
    None
}

fn find_str_end(chars: &[char], start: usize, needle: &[char]) -> Option<usize> {
    let mut i = start;
    while i + needle.len() <= chars.len() {
        if &chars[i..i + needle.len()] == needle {
            return Some(i);
        }
        i += 1;
    }
    None
}

fn find_single_dollar_end(chars: &[char], start: usize) -> Option<usize> {
    let mut i = start;
    while i < chars.len() {
        if chars[i] == '\\' {
            i += 2;
            continue;
        }
        if chars[i] == '$' && chars.get(i + 1) != Some(&'$') {
            return Some(i);
        }
        i += 1;
    }
    None
}

fn find_emphasis_end(chars: &[char], start: usize, width: usize) -> Option<usize> {
    let mut i = start;
    while i + width <= chars.len() {
        if chars[i] == '\\' {
            i += 2;
            continue;
        }
        if chars[i] == '$'
            && let Some(end) = find_single_dollar_end(chars, i + 1)
        {
            i = end + 1;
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

fn convert_math(tex: &str, depth: usize) -> String {
    if depth >= MAX_DEPTH {
        return tex.to_owned();
    }
    let chars: Vec<char> = tex.chars().collect();
    let mut out = String::with_capacity(tex.len());
    let mut i = 0;

    while i < chars.len() {
        let c = chars[i];

        // Unwrap bare `{...}` groups.
        if c == '{' {
            if let Some(end) = find_balanced_braces(&chars, i) {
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
            let (arg, next) = take_math_arg(&chars, i + 1);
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
            if cmd == "begin" {
                let (env_raw, after_begin) = take_math_arg(&chars, skip_spaces(&chars, i));
                let env = env_raw.trim();
                let end_marker: Vec<char> = format!("\\end{{{env}}}").chars().collect();
                if let Some(end_pos) = find_str_end(&chars, after_begin, &end_marker) {
                    let body: String = chars[after_begin..end_pos].iter().collect();
                    out.push_str(&convert_env(env, &body, depth + 1));
                    i = end_pos + end_marker.len();
                    continue;
                }
            }

            // Fractions.
            if matches!(cmd.as_str(), "frac" | "dfrac" | "tfrac" | "cfrac") {
                let (num_raw, after_num) = take_math_arg(&chars, skip_spaces(&chars, i));
                let (den_raw, after_den) = take_math_arg(&chars, skip_spaces(&chars, after_num));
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
                    && let Some(close) = find_matching(&chars, pos, '[', ']')
                {
                    let idx_raw: String = chars[pos + 1..close].iter().collect();
                    index = Some(convert_math(idx_raw.trim(), depth + 1));
                    pos = skip_spaces(&chars, close + 1);
                }
                let (body_raw, after_body) = take_math_arg(&chars, pos);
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
                let (n_raw, after_n) = take_math_arg(&chars, skip_spaces(&chars, i));
                let (k_raw, after_k) = take_math_arg(&chars, skip_spaces(&chars, after_n));
                let n = convert_math(n_raw.trim(), depth + 1);
                let k = convert_math(k_raw.trim(), depth + 1);
                out.push_str(&format!("⟦ binom: {n} ; {k} ⟧"));
                i = after_k;
                continue;
            }

            // Box & Cancel.
            if cmd == "boxed" {
                let (body_raw, after) = take_math_arg(&chars, skip_spaces(&chars, i));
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
                let (body_raw, after) = take_math_arg(&chars, skip_spaces(&chars, i));
                out.push_str(&format!(
                    "⟦ {head}: {} ⟧",
                    convert_math(body_raw.trim(), depth + 1)
                ));
                i = after;
                continue;
            }

            // Math alphabets.
            if matches!(cmd.as_str(), "mathbb" | "mathcal" | "mathscr" | "mathfrak") {
                let (body_raw, after) = take_math_arg(&chars, skip_spaces(&chars, i));
                for ch in body_raw.chars() {
                    out.push(map_math_alphabet(&cmd, ch));
                }
                i = after;
                continue;
            }

            // Text / upright font wrappers.
            if matches!(
                cmd.as_str(),
                "text" | "mathrm" | "mathbf" | "mathit" | "operatorname" | "mathsf" | "mathtt"
            ) {
                let (body_raw, after) = take_math_arg(&chars, skip_spaces(&chars, i));
                if cmd == "text" {
                    out.push_str(&body_raw);
                } else {
                    out.push_str(&convert_math(&body_raw, depth + 1));
                }
                i = after;
                continue;
            }

            // Combining accents.
            if let Some(mark) = accent_mark(&cmd) {
                let (body_raw, after) = take_math_arg(&chars, skip_spaces(&chars, i));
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
    let rows = split_env_rows(body);
    if let Some(head) = header {
        let mut rendered_rows = Vec::with_capacity(rows.len());
        for row in rows {
            let cells = split_env_cells(&row);
            let converted: Vec<String> = cells
                .into_iter()
                .map(|c| {
                    let v = convert_math(c.trim(), depth + 1);
                    if needs_table_quote(&v) || v.contains("  ") {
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
                convert_math(&r.replace('&', " "), depth + 1)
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
        if chars[i] == '{' {
            depth += 1;
        } else if chars[i] == '}' {
            depth = depth.saturating_sub(1);
        } else if depth == 0 && chars[i] == '\\' && chars.get(i + 1) == Some(&'\\') {
            rows.push(cur.trim().to_owned());
            cur.clear();
            i += 2;
            continue;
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
        if chars[i] == '\\' && chars.get(i + 1) == Some(&'&') {
            cur.push_str("\\&");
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

fn find_balanced_braces(chars: &[char], start: usize) -> Option<usize> {
    let mut depth = 0usize;
    let mut i = start;
    while i < chars.len() {
        if chars[i] == '\\' {
            i += 2;
            continue;
        }
        if chars[i] == '{' {
            depth += 1;
        } else if chars[i] == '}' {
            depth -= 1;
            if depth == 0 {
                return Some(i);
            }
        }
        i += 1;
    }
    None
}

fn take_math_arg(chars: &[char], start: usize) -> (String, usize) {
    let i = skip_spaces(chars, start);
    let Some(&ch) = chars.get(i) else {
        return (String::new(), i);
    };
    if ch == '{'
        && let Some(end) = find_balanced_braces(chars, i)
    {
        return (chars[i + 1..end].iter().collect(), end + 1);
    }
    if ch == '\\' {
        let mut end = i + 1;
        while end < chars.len() && chars[end].is_ascii_alphabetic() {
            end += 1;
        }
        if end == i + 1 {
            end = (i + 2).min(chars.len());
            return (chars[i..end].iter().collect(), end);
        }
        let cmd: String = chars[i + 1..end].iter().collect();
        if matches!(
            cmd.as_str(),
            "mathbb"
                | "mathcal"
                | "mathscr"
                | "mathfrak"
                | "text"
                | "mathrm"
                | "mathbf"
                | "mathit"
                | "hat"
                | "widehat"
                | "bar"
                | "overline"
                | "vec"
                | "dot"
                | "ddot"
                | "tilde"
                | "sqrt"
                | "boxed"
                | "cancel"
        ) {
            let (inner, after) = take_math_arg(chars, end);
            return (format!("\\{cmd}{{{inner}}}"), after);
        }
        if matches!(cmd.as_str(), "frac" | "dfrac" | "tfrac" | "binom") {
            let (a, after_a) = take_math_arg(chars, end);
            let (b, after_b) = take_math_arg(chars, after_a);
            return (format!("\\{cmd}{{{a}}}{{{b}}}"), after_b);
        }
        return (chars[i..end].iter().collect(), end);
    }
    (ch.to_string(), i + 1)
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
    use super::prepare;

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
}
