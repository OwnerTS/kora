//! Quote-, char-, f-string-, and multiline-aware lexer helpers for `.kora` templates.

#[derive(Clone, Debug)]
pub struct LogicalLine {
    pub indent: usize,
    pub line_no: u64,
    pub col: u64,
    pub text: String,
    pub had_tab: bool,
}

/// Strips `# ...` comments outside `"..."`, `'...'`, and `f"..."` strings.
/// Correctly handles escaped quotes and nested `{ ... }` interpolation blocks.
pub fn strip_comment(line: &str) -> &str {
    let bytes = line.as_bytes();
    let mut i = 0usize;
    let mut in_double = false;
    let mut in_single = false;
    let mut is_fstr = false;
    let mut brace_stack: Vec<usize> = Vec::new(); // brace depth per active f-string
    let mut escape = false;

    while i < bytes.len() {
        let b = bytes[i];
        if escape {
            escape = false;
            i += 1;
            continue;
        }
        if (in_double || in_single) && b == b'\\' {
            escape = true;
            i += 1;
            continue;
        }
        if in_double {
            if is_fstr && b == b'{' {
                if bytes.get(i + 1) == Some(&b'{') {
                    i += 2;
                    continue;
                }
                brace_stack.push(1);
                in_double = false;
                i += 1;
                continue;
            }
            if b == b'"' {
                in_double = false;
                is_fstr = false;
            }
            i += 1;
            continue;
        }
        if in_single {
            if b == b'\'' {
                in_single = false;
            }
            i += 1;
            continue;
        }

        // Not inside quotes
        if b == b'#' {
            return &line[..i];
        }
        if b == b'"' {
            let prev_f = i > 0
                && bytes[i - 1] == b'f'
                && (i == 1 || !is_ident_byte(bytes[i - 2]));
            in_double = true;
            is_fstr = prev_f;
            i += 1;
            continue;
        }
        if b == b'\'' {
            in_single = true;
            i += 1;
            continue;
        }
        if let Some(depth) = brace_stack.last_mut() {
            if b == b'{' {
                *depth += 1;
            } else if b == b'}' {
                *depth -= 1;
                if *depth == 0 {
                    brace_stack.pop();
                    in_double = true;
                    is_fstr = true;
                }
            }
        }
        i += 1;
    }
    line
}

/// Scans physical lines into logical lines, joining unclosed `(...)`, `[...]`, `{...}` calls/headers.
/// Returns `(logical_lines, errors)` so multiple lexical issues can be reported at once.
pub fn scan_logical_lines(text: &str) -> (Vec<LogicalLine>, Vec<(u64, u64, String)>) {
    let mut out = Vec::new();
    let mut errs = Vec::new();
    let mut buf: Option<LogicalLine> = None;
    let mut depth: i32 = 0;

    for (idx, raw) in text.lines().enumerate() {
        let line_no = (idx + 1) as u64;
        let had_tab = raw.contains('\t');
        if had_tab {
            let tab_col = (raw.find('\t').unwrap_or(0) + 1) as u64;
            errs.push((
                line_no,
                tab_col,
                format!("Tabs are not allowed in .kora files (line {}); use 4 spaces", line_no),
            ));
        }
        let stripped = strip_comment(raw);
        let trimmed = stripped.trim();
        if trimmed.is_empty() {
            continue;
        }
        let indent = raw.bytes().take_while(|b| *b == b' ' || *b == b'\t').count();

        if let Some(mut cur) = buf.take() {
            // Continuation line inside unclosed delimiters.
            cur.text.push(' ');
            cur.text.push_str(trimmed);
            cur.had_tab |= had_tab;
            depth += delimiter_delta(trimmed);
            if depth <= 0 {
                depth = 0;
                out.push(cur);
            } else {
                buf = Some(cur);
            }
        } else {
            let d = delimiter_delta(trimmed);
            let ll = LogicalLine {
                indent,
                line_no,
                col: (indent + 1) as u64,
                text: trimmed.to_string(),
                had_tab,
            };
            if d > 0 {
                depth = d;
                buf = Some(ll);
            } else {
                out.push(ll);
            }
        }
    }

    if let Some(unclosed) = buf {
        errs.push((
            unclosed.line_no,
            unclosed.col,
            format!(
                "Unclosed delimiter starting at line {}: '{}'",
                unclosed.line_no, unclosed.text
            ),
        ));
        out.push(unclosed);
    }

    (out, errs)
}

/// Computes net open-minus-close count for `()`, `[]`, `{}` outside strings/chars.
pub fn delimiter_delta(s: &str) -> i32 {
    let mut delta = 0i32;
    visit_code_bytes(s, |_, b| match b {
        b'(' | b'[' | b'{' => delta += 1,
        b')' | b']' | b'}' => delta -= 1,
        _ => {}
    });
    delta
}

/// Visits every byte in `s` that is in code position (skipping string/char literal text
/// while descending into `f"..."` interpolation `{ ... }` expressions).
pub fn visit_code_bytes(s: &str, mut f: impl FnMut(usize, u8)) {
    let bytes = s.as_bytes();
    let mut i = 0usize;
    let mut in_double = false;
    let mut in_single = false;
    let mut is_fstr = false;
    let mut brace_stack: Vec<usize> = Vec::new();
    let mut escape = false;

    while i < bytes.len() {
        let b = bytes[i];
        if escape {
            escape = false;
            i += 1;
            continue;
        }
        if (in_double || in_single) && b == b'\\' {
            escape = true;
            i += 1;
            continue;
        }
        if in_double {
            if is_fstr && b == b'{' {
                if bytes.get(i + 1) == Some(&b'{') {
                    i += 2;
                    continue;
                }
                brace_stack.push(1);
                in_double = false;
                i += 1;
                continue;
            }
            if b == b'"' {
                in_double = false;
                is_fstr = false;
            }
            i += 1;
            continue;
        }
        if in_single {
            if b == b'\'' {
                in_single = false;
            }
            i += 1;
            continue;
        }
        if b == b'#' {
            break;
        }
        if b == b'"' {
            let prev_f = i > 0
                && bytes[i - 1] == b'f'
                && (i == 1 || !is_ident_byte(bytes[i - 2]));
            in_double = true;
            is_fstr = prev_f;
            i += 1;
            continue;
        }
        if b == b'\'' {
            in_single = true;
            i += 1;
            continue;
        }
        if let Some(depth) = brace_stack.last_mut() {
            if b == b'{' {
                *depth += 1;
                f(i, b);
                i += 1;
                continue;
            } else if b == b'}' {
                *depth -= 1;
                if *depth == 0 {
                    brace_stack.pop();
                    in_double = true;
                    is_fstr = true;
                    i += 1;
                    continue;
                }
                f(i, b);
                i += 1;
                continue;
            }
        }
        f(i, b);
        i += 1;
    }
}

/// Returns true if `expr` references identifier `ident` in real code position
/// (ignoring string/char literal bodies and comments, descending into `f"..."` interpolations,
/// and ignoring member field names after `.`).
pub fn references_ident(expr: &str, ident: &str) -> bool {
    if ident.is_empty() {
        return false;
    }
    let bytes = expr.as_bytes();
    let id_bytes = ident.as_bytes();
    let mut code_mask = vec![false; bytes.len()];
    visit_code_bytes(expr, |idx, _| {
        code_mask[idx] = true;
    });

    let mut i = 0usize;
    while i + id_bytes.len() <= bytes.len() {
        if code_mask[i] && &bytes[i..i + id_bytes.len()] == id_bytes {
            // Every byte of the match must be in code position.
            let all_code = (i..i + id_bytes.len()).all(|k| code_mask[k]);
            let left_ok = if i == 0 || !code_mask[i - 1] {
                true
            } else {
                let prev = bytes[i - 1];
                !is_ident_byte(prev) && prev != b'.'
            };
            let end = i + id_bytes.len();
            let right_ok = if end >= bytes.len() || !code_mask[end] {
                true
            } else {
                !is_ident_byte(bytes[end])
            };
            if all_code && left_ok && right_ok {
                return true;
            }
        }
        i += 1;
    }
    false
}

/// Splits an argument list on top-level commas, respecting quotes, char literals, f-strings,
/// and nested `()`, `[]`, `{}`.
pub fn split_top_level_commas(s: &str, line_no: u64) -> Result<Vec<String>, String> {
    let bytes = s.as_bytes();
    let mut depth = 0i32;
    let mut cut_points = Vec::new();
    let mut err: Option<String> = None;

    visit_code_bytes(s, |idx, b| {
        if err.is_some() {
            return;
        }
        match b {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => {
                depth -= 1;
                if depth < 0 {
                    err = Some(format!("Unmatched closing delimiter at line {}", line_no));
                }
            }
            b',' if depth == 0 => cut_points.push(idx),
            _ => {}
        }
    });

    if let Some(e) = err {
        return Err(e);
    }
    if depth != 0 {
        return Err(format!("Unclosed delimiter in argument list at line {}", line_no));
    }

    // Check for unterminated literal quickly by scanning quotes outside code
    if has_unterminated_quote(s) {
        return Err(format!("Unterminated string or char literal at line {}", line_no));
    }

    let mut out = Vec::new();
    let mut start = 0usize;
    for cut in cut_points {
        out.push(s[start..cut].to_string());
        start = cut + 1;
    }
    if start < bytes.len() && !s[start..].trim().is_empty() {
        out.push(s[start..].to_string());
    }
    Ok(out)
}

fn has_unterminated_quote(s: &str) -> bool {
    let bytes = s.as_bytes();
    let mut i = 0usize;
    let mut in_double = false;
    let mut in_single = false;
    let mut is_fstr = false;
    let mut brace_stack: Vec<usize> = Vec::new();
    let mut escape = false;
    while i < bytes.len() {
        let b = bytes[i];
        if escape {
            escape = false;
            i += 1;
            continue;
        }
        if (in_double || in_single) && b == b'\\' {
            escape = true;
            i += 1;
            continue;
        }
        if in_double {
            if is_fstr && b == b'{' {
                if bytes.get(i + 1) == Some(&b'{') {
                    i += 2;
                    continue;
                }
                brace_stack.push(1);
                in_double = false;
                i += 1;
                continue;
            }
            if b == b'"' {
                in_double = false;
                is_fstr = false;
            }
            i += 1;
            continue;
        }
        if in_single {
            if b == b'\'' {
                in_single = false;
            }
            i += 1;
            continue;
        }
        if b == b'"' {
            let prev_f = i > 0
                && bytes[i - 1] == b'f'
                && (i == 1 || !is_ident_byte(bytes[i - 2]));
            in_double = true;
            is_fstr = prev_f;
        } else if b == b'\'' {
            in_single = true;
        } else if let Some(d) = brace_stack.last_mut() {
            if b == b'{' {
                *d += 1;
            } else if b == b'}' {
                *d -= 1;
                if *d == 0 {
                    brace_stack.pop();
                    in_double = true;
                    is_fstr = true;
                }
            }
        }
        i += 1;
    }
    in_double || in_single || !brace_stack.is_empty()
}

/// Splits `key = value` at top level, rejecting `==`, `!=`, `<=`, `>=`, `<=>`, `=>`.
pub fn split_top_level_eq(s: &str) -> Option<(&str, &str)> {
    let bytes = s.as_bytes();
    let mut depth = 0i32;
    let mut found = None;
    visit_code_bytes(s, |i, b| {
        if found.is_some() {
            return;
        }
        match b {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth -= 1,
            b'=' if depth == 0 => {
                let prev = if i > 0 { bytes[i - 1] } else { 0 };
                let next = bytes.get(i + 1).copied().unwrap_or(0);
                if matches!(prev, b'!' | b'<' | b'>' | b'=') || matches!(next, b'=' | b'>') {
                    return;
                }
                found = Some(i);
            }
            _ => {}
        }
    });
    found.map(|idx| (&s[..idx], &s[idx + 1..]))
}

/// Splits two-way binding `prop <=> signal` at top level.
pub fn split_two_way(s: &str) -> Option<(&str, &str)> {
    let bytes = s.as_bytes();
    let mut depth = 0i32;
    let mut found = None;
    visit_code_bytes(s, |i, b| {
        if found.is_some() {
            return;
        }
        match b {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth -= 1,
            b'<' if depth == 0
                && bytes.get(i + 1) == Some(&b'=')
                && bytes.get(i + 2) == Some(&b'>') =>
            {
                found = Some(i);
            }
            _ => {}
        }
    });
    found.map(|idx| (&s[..idx], &s[idx + 3..]))
}

/// Splits `key: value` at top level (used for inline event handlers `onClick: expr`).
pub fn split_top_level_colon(s: &str) -> Option<(&str, &str)> {
    let mut depth = 0i32;
    let mut found = None;
    visit_code_bytes(s, |i, b| {
        if found.is_some() {
            return;
        }
        match b {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth -= 1,
            b':' if depth == 0 => {
                found = Some(i);
            }
            _ => {}
        }
    });
    found.map(|idx| (&s[..idx], &s[idx + 1..]))
}

/// Splits `pattern -> body` at top level (used for `when` arms).
pub fn split_arrow(s: &str) -> Option<(&str, &str)> {
    let bytes = s.as_bytes();
    let mut depth = 0i32;
    let mut found = None;
    visit_code_bytes(s, |i, b| {
        if found.is_some() {
            return;
        }
        match b {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth -= 1,
            b'-' if depth == 0 && bytes.get(i + 1) == Some(&b'>') => {
                found = Some(i);
            }
            _ => {}
        }
    });
    found.map(|idx| (&s[..idx], &s[idx + 2..]))
}

/// Finds matching top-level `(` ... `)` bounds for a widget/component call head.
pub fn split_call_head(head: &str) -> Option<(&str, &str)> {
    let mut depth = 0i32;
    let mut open_idx = None;
    let mut close_idx = None;
    visit_code_bytes(head, |i, b| {
        if b == b'(' {
            if depth == 0 && open_idx.is_none() {
                open_idx = Some(i);
            }
            depth += 1;
        } else if b == b')' {
            depth -= 1;
            if depth == 0 && open_idx.is_some() && close_idx.is_none() {
                close_idx = Some(i);
            }
        }
    });
    let oi = open_idx?;
    let ci = close_idx?;
    if !head[ci + 1..].trim().is_empty() {
        return None;
    }
    Some((head[..oi].trim(), &head[oi + 1..ci]))
}

/// Extracts all `Symbol.<NAME>` occurrences in code position, returning `(name, byte_offset)`.
pub fn extract_symbol_refs(expr: &str) -> Vec<(String, usize)> {
    let bytes = expr.as_bytes();
    let mut code_mask = vec![false; bytes.len()];
    visit_code_bytes(expr, |idx, _| code_mask[idx] = true);
    let needle = b"Symbol.";
    let mut out = Vec::new();
    let mut i = 0usize;
    while i + needle.len() <= bytes.len() {
        if code_mask[i] && &bytes[i..i + needle.len()] == needle {
            let left_ok = i == 0 || !code_mask[i - 1] || !is_ident_byte(bytes[i - 1]);
            if left_ok {
                let start = i + needle.len();
                let mut end = start;
                while end < bytes.len() && code_mask[end] && is_ident_byte(bytes[end]) {
                    end += 1;
                }
                if end > start {
                    out.push((expr[start..end].to_string(), i));
                }
                i = end;
                continue;
            }
        }
        i += 1;
    }
    out
}

/// Extracts all 8-digit ARGB hex literals `0xAARRGGBB` in code position.
pub fn extract_hex_colors(expr: &str) -> Vec<(u32, String, usize)> {
    let bytes = expr.as_bytes();
    let mut code_mask = vec![false; bytes.len()];
    visit_code_bytes(expr, |idx, _| code_mask[idx] = true);
    let mut out = Vec::new();
    let mut i = 0usize;
    while i + 10 <= bytes.len() {
        if code_mask[i]
            && bytes[i] == b'0'
            && (bytes[i + 1] == b'x' || bytes[i + 1] == b'X')
            && (i == 0 || !code_mask[i - 1] || !is_ident_byte(bytes[i - 1]))
        {
            let hex = &bytes[i + 2..i + 10];
            let boundary_ok =
                i + 10 == bytes.len() || !code_mask[i + 10] || !is_ident_byte(bytes[i + 10]);
            if boundary_ok && hex.iter().all(|b| b.is_ascii_hexdigit()) {
                let raw = &expr[i..i + 10];
                if let Ok(val) = u32::from_str_radix(&expr[i + 2..i + 10], 16) {
                    out.push((val, raw.to_string(), i));
                    i += 10;
                    continue;
                }
            }
        }
        i += 1;
    }
    out
}

/// Returns `Some(sig_name)` if `expr` is literally `<ident>.get()`.
pub fn bare_signal_get(expr: &str) -> Option<&str> {
    let t = expr.trim();
    let base = t.strip_suffix(".get()")?.trim();
    if is_valid_ident(base) {
        Some(base)
    } else {
        None
    }
}

/// Returns `Some(ident)` if `expr` is a plain identifier.
pub fn bare_ident(expr: &str) -> Option<&str> {
    let t = expr.trim();
    if is_valid_ident(t) { Some(t) } else { None }
}

pub fn is_valid_ident(s: &str) -> bool {
    let mut chars = s.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    (first.is_ascii_alphabetic() || first == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

pub fn validate_ident(s: &str, what: &str, line_no: u64) -> Result<(), String> {
    if s.is_empty() {
        return Err(format!("Missing {} at line {}", what, line_no));
    }
    if !is_valid_ident(s) {
        return Err(format!(
            "Invalid {} '{}' at line {} (GL-26 identifiers cannot contain '$' or punctuation)",
            what, s, line_no
        ));
    }
    Ok(())
}

#[inline]
pub fn is_ident_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strip_comment_ignores_single_double_and_fstrings() {
        assert_eq!(strip_comment("Text(\"a # b\") # tail"), "Text(\"a # b\") ");
        assert_eq!(strip_comment("Text('#not comment') # tail"), "Text('#not comment') ");
        assert_eq!(strip_comment("Text(f\"val={x.get('#')}\") # end"), "Text(f\"val={x.get('#')}\") ");
    }

    #[test]
    fn references_ident_ignores_strings_and_reads_fstrings() {
        assert!(!references_ident("\"count\"", "count"));
        assert!(!references_ident("'count'", "count"));
        assert!(!references_ident("foo.count", "count"));
        assert!(!references_ident("counter.get()", "count"));
        assert!(references_ident("count.get()", "count"));
        assert!(references_ident("f\"Count: {count.get()}\"", "count"));
        assert!(!references_ident("f\"count is {other.get()}\"", "count"));
    }

    #[test]
    fn multiline_call_joins_cleanly() {
        let src = "component Demo:\n    Column(\n        gap=8,\n        padding=16\n    ):\n        Text(\"hi\")\n";
        let (lines, errs) = scan_logical_lines(src);
        assert!(errs.is_empty());
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[1].text, "Column( gap=8, padding=16 ):");
        assert_eq!(lines[1].line_no, 2);
    }

    #[test]
    fn extracts_symbols_and_hex_colors_only_in_code() {
        let expr = "Icon(Symbol.WAND_STARS), Text(\"Symbol.FAKE 0xFF112233\"), bg=0xFF6750A4";
        let syms = extract_symbol_refs(expr);
        assert_eq!(syms.len(), 1);
        assert_eq!(syms[0].0, "WAND_STARS");
        let hexes = extract_hex_colors(expr);
        assert_eq!(hexes.len(), 1);
        assert_eq!(hexes[0].0, 0xFF6750A4);
    }

    #[test]
    fn splits_two_way_and_eq_safely() {
        assert_eq!(split_two_way("checked <=> expanded"), Some(("checked ", " expanded")));
        assert_eq!(split_top_level_eq("checked <=> expanded"), None);
        assert_eq!(split_top_level_eq("a == b"), None);
        assert_eq!(split_top_level_eq("role=primary"), Some(("role", "primary")));
    }
}
