//! Finds a third-party trademark in text people see (docs/feature-names.md).

/// Internal symbols that may carry the old name.
const INTERNAL: [&str; 3] = [
    "BaedekerCatalog",
    "travelcraft_baedeker",
    "travelcraft-baedeker",
];

/// Lines of `text` that still say "Baedeker" outside internal symbols. For Rust files, comments
/// are skipped.
pub fn trademark_lines(text: &str, is_rust: bool) -> Vec<usize> {
    text.lines()
        .enumerate()
        .filter(|(_, line)| {
            let mut shown = if is_rust {
                line.split("// ").next().unwrap_or_default().to_string()
            } else {
                (*line).to_string()
            };
            if is_rust && shown.trim_start().starts_with("//") {
                return false;
            }
            for symbol in INTERNAL {
                shown = shown.replace(symbol, "");
            }
            shown.to_lowercase().contains("baedeker")
        })
        .map(|(i, _)| i + 1)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::trademark_lines;

    #[test]
    fn finds_shown_text_only() {
        let src = "//! Baedeker notes\nuse travelcraft_baedeker::BaedekerCatalog; // Baedeker\nlet t = \"Baedeker 2030\";\n";
        assert_eq!(trademark_lines(src, true), vec![3]);
        assert_eq!(trademark_lines("# Guide\nBAEDEKER tree\n", false), vec![2]);
    }
}
