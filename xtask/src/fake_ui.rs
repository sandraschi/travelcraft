//! Finds UI handlers that only claim success.
//!
//! A handler is fake when all it does is put a fixed text in the status bar (and close the
//! menu), or when it does nothing at all. Every button must do work, switch a view, or not exist.

/// Places where a handler block can start.
const MARKERS: [&str; 2] = [".clicked()", "Box::new(|app|"];

/// Status texts the person reads. Setting only one of these is a claim, not an action.
const STATUS_FIELDS: [&str; 2] = [".status_msg", ".chat_status"];

/// Returns `(line, first line of the handler)` for every fake handler in `source`.
pub fn find_fake_handlers(source: &str) -> Vec<(usize, String)> {
    let code = blank_text(source);
    let mut hits = Vec::new();
    for marker in MARKERS {
        for (at, _) in code.match_indices(marker) {
            let after = at + marker.len();
            let Some(open) = code[after..].find(['{', ';']).map(|i| after + i) else {
                continue;
            };
            if code.as_bytes().get(open) != Some(&b'{') {
                continue;
            }
            let Some(close) = matching_brace(&code, open) else {
                continue;
            };
            if is_fake_body(&code[open + 1..close]) {
                let line = source[..at].matches('\n').count() + 1;
                let text = source.lines().nth(line - 1).unwrap_or_default();
                hits.push((line, text.trim().to_string()));
            }
        }
    }
    hits.sort();
    hits
}

fn is_fake_body(body: &str) -> bool {
    let mut claims = false;
    let mut statements = 0;
    for statement in body.split(';').map(str::trim).filter(|s| !s.is_empty()) {
        statements += 1;
        if statement == "ui.close()" {
            continue;
        }
        let Some((left, right)) = statement.split_once('=') else {
            return false;
        };
        let is_status = STATUS_FIELDS.iter().any(|f| left.trim().ends_with(f));
        let right = right.trim();
        if !is_status || !(right.starts_with('"') || right.starts_with("format!(")) {
            return false;
        }
        claims = true;
    }
    claims || statements == 0
}

fn matching_brace(code: &str, open: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (i, b) in code.bytes().enumerate().skip(open) {
        match b {
            b'{' => depth += 1,
            b'}' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
    }
    None
}

/// Same length and line breaks as `source`, with string contents and `//` comments turned into
/// spaces, so braces and semicolons inside them do not count.
fn blank_text(source: &str) -> String {
    let mut out = Vec::with_capacity(source.len());
    let bytes = source.as_bytes();
    let keep = |b: u8| if b == b'\n' { b'\n' } else { b' ' };
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'/' if bytes.get(i + 1) == Some(&b'/') => {
                while i < bytes.len() && bytes[i] != b'\n' {
                    out.push(b' ');
                    i += 1;
                }
            }
            // A quoted character such as '"' or '{'.
            b'\'' if bytes.get(i + 2) == Some(&b'\'') => {
                out.extend_from_slice(b"   ");
                i += 3;
            }
            b'"' => {
                out.push(b'"');
                i += 1;
                while i < bytes.len() && bytes[i] != b'"' {
                    if bytes[i] == b'\\' && i + 1 < bytes.len() {
                        out.push(b' ');
                        i += 1;
                    }
                    out.push(keep(bytes[i]));
                    i += 1;
                }
                if i < bytes.len() {
                    out.push(b'"');
                    i += 1;
                }
            }
            b => {
                out.push(if b.is_ascii() { b } else { b' ' });
                i += 1;
            }
        }
    }
    String::from_utf8(out).unwrap_or_default()
}
#[cfg(test)]
mod tests {
    use super::find_fake_handlers;

    #[test]
    fn flags_status_only_handler() {
        let src = "fn f() {\n    if ui.button(\"X\").clicked() {\n        self.status_msg = \"Done; {ok}\".to_string();\n        ui.close();\n    }\n}\n";
        let hits = find_fake_handlers(src);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].0, 2);
        assert!(hits[0].1.contains("ui.button(\"X\")"));
    }

    #[test]
    fn flags_empty_handler() {
        let src = "if ui.button(\"X\").clicked() { // later\n }";
        assert_eq!(find_fake_handlers(src).len(), 1);
    }

    #[test]
    fn flags_status_only_palette_entry() {
        let src = "Box::new(|app| { app.status_msg = \"Published\".into(); })";
        assert_eq!(find_fake_handlers(src).len(), 1);
    }

    #[test]
    fn accepts_handler_that_acts() {
        let src = "if ui.button(\"X\").clicked() { self.run_transit(\"status\"); self.status_msg = \"Done\".to_string(); ui.close(); }";
        assert!(find_fake_handlers(src).is_empty());
    }

    #[test]
    fn accepts_tab_switch() {
        let src = "if ui.button(\"X\").clicked() { self.active_tab = ActiveViewTab::Journal; ui.close(); }";
        assert!(find_fake_handlers(src).is_empty());
    }

    #[test]
    fn accepts_computed_status_and_plain_close() {
        let computed = "if ui.button(\"X\").clicked() { self.status_msg = self.export(); }";
        assert!(find_fake_handlers(computed).is_empty());
        let close = "if ui.button(\"Cancel\").clicked() { ui.close(); }";
        assert!(find_fake_handlers(close).is_empty());
    }

    #[test]
    fn ignores_clicked_without_a_block() {
        let src = "let send = ui.button(\"Send\").clicked();\nif other { self.status_msg = \"x\".to_string(); }";
        assert!(find_fake_handlers(src).is_empty());
    }
}
