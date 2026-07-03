//! Extraction of `[[wikilinks]]` (SPEC §4).

/// Extracts wikilink targets from a block of text, in order of appearance.
///
/// Lines inside fenced code blocks (``` or ~~~) are skipped. Inline code
/// spans are currently not excluded; SPEC §4 makes that a SHOULD, and it is
/// left for a future version.
pub fn extract_wikilinks(text: &str) -> Vec<String> {
    let mut links = Vec::new();
    let mut in_fence = false;
    for line in text.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            in_fence = !in_fence;
            continue;
        }
        if !in_fence {
            scan_line(line, &mut links);
        }
    }
    links
}

/// Scans a single line (no fence handling) for wikilinks.
pub fn scan_line(line: &str, out: &mut Vec<String>) {
    let mut rest = line;
    while let Some(open) = rest.find("[[") {
        let after = &rest[open + 2..];
        let Some(close) = after.find("]]") else {
            return;
        };
        let target = &after[..close];
        if !target.is_empty() && !target.contains('[') && !target.contains(']') {
            out.push(target.to_string());
        }
        rest = &after[close + 2..];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn basic_links() {
        assert_eq!(
            extract_wikilinks("See [[first]] and [[second.namespaced]]"),
            vec!["first", "second.namespaced"]
        );
    }

    #[test]
    fn empty_and_unterminated_are_ignored() {
        assert!(extract_wikilinks("[[]] and [[unclosed").is_empty());
    }

    #[test]
    fn code_fences_are_skipped() {
        let text = "[[real]]\n```\n[[not a link]]\n```\n[[also real]]";
        assert_eq!(extract_wikilinks(text), vec!["real", "also real"]);
    }

    #[test]
    fn multiple_on_one_line() {
        assert_eq!(extract_wikilinks("[[a]][[b]] [[c]]"), vec!["a", "b", "c"]);
    }
}
