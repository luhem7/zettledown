//! Parsing of TODO items (SPEC §3): `- [S] text z{{ ... }}`.

use std::fmt;

use crate::metadata::{Metadata, MetadataError, find_metadata_block};

/// The four TODO states and the character that denotes each.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TodoState {
    /// `- [ ]` — recorded, not yet started.
    Recorded,
    /// `- [.]` — started.
    Started,
    /// `- [x]` — completed.
    Completed,
    /// `- [/]` — canceled.
    Canceled,
}

impl TodoState {
    pub fn from_char(c: char) -> Option<Self> {
        match c {
            ' ' => Some(Self::Recorded),
            '.' => Some(Self::Started),
            'x' => Some(Self::Completed),
            '/' => Some(Self::Canceled),
            _ => None,
        }
    }

    pub fn as_char(self) -> char {
        match self {
            Self::Recorded => ' ',
            Self::Started => '.',
            Self::Completed => 'x',
            Self::Canceled => '/',
        }
    }
}

impl fmt::Display for TodoState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}]", self.as_char())
    }
}

/// A single TODO item.
#[derive(Debug, Clone, PartialEq)]
pub struct Todo {
    pub state: TodoState,
    /// The item text, with the state box and inline metadata removed.
    pub text: String,
    /// Inline metadata; empty if the line carried none.
    pub metadata: Metadata,
    /// 1-based line number in the source document.
    pub line: usize,
}

/// Parses one line as a TODO.
///
/// Returns `Ok(None)` for lines that are not TODOs at all, and an error for
/// lines that are TODOs but carry malformed inline metadata.
pub fn parse_todo_line(line: &str, line_no: usize) -> Result<Option<Todo>, MetadataError> {
    let trimmed = line.trim_start();
    let Some(rest) = trimmed.strip_prefix("- [") else {
        return Ok(None);
    };
    let mut chars = rest.chars();
    let Some(state) = chars.next().and_then(TodoState::from_char) else {
        return Ok(None);
    };
    let Some(content) = chars.as_str().strip_prefix(']') else {
        return Ok(None);
    };

    let (text, metadata) = match find_metadata_block(content, 0) {
        Some(Ok(block)) => {
            let text = format!(
                "{}{}",
                &content[..block.span.start],
                &content[block.span.end..]
            );
            (text, block.json)
        }
        Some(Err((_, e))) => return Err(e),
        None => (content.to_string(), Metadata::new()),
    };

    Ok(Some(Todo {
        state,
        text: text.trim().to_string(),
        metadata,
        line: line_no,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn todo(line: &str) -> Todo {
        parse_todo_line(line, 1).unwrap().expect("expected a TODO")
    }

    #[test]
    fn all_four_states() {
        assert_eq!(todo("- [ ] a").state, TodoState::Recorded);
        assert_eq!(todo("- [.] a").state, TodoState::Started);
        assert_eq!(todo("- [x] a").state, TodoState::Completed);
        assert_eq!(todo("- [/] a").state, TodoState::Canceled);
    }

    #[test]
    fn text_is_extracted() {
        assert_eq!(todo("- [ ] Write the spec").text, "Write the spec");
    }

    #[test]
    fn indented_todos_are_recognized() {
        let t = todo("    - [x] nested item");
        assert_eq!(t.state, TodoState::Completed);
        assert_eq!(t.text, "nested item");
    }

    #[test]
    fn inline_metadata() {
        let t = todo(r#"- [x] Ship it z{{ "started": "2024-02-15", "completed": "2024-02-18" }}"#);
        assert_eq!(t.text, "Ship it");
        assert_eq!(t.metadata.get("started").unwrap(), &json!("2024-02-15"));
        assert_eq!(t.metadata.get("completed").unwrap(), &json!("2024-02-18"));
    }

    #[test]
    fn empty_inline_metadata() {
        let t = todo("- [ ] Fix the bug z{{ }}");
        assert_eq!(t.text, "Fix the bug");
        assert!(t.metadata.is_empty());
    }

    #[test]
    fn malformed_inline_metadata_is_an_error() {
        assert!(parse_todo_line("- [ ] bad z{{ not json }}", 1).is_err());
    }

    #[test]
    fn non_todo_lines() {
        assert_eq!(parse_todo_line("plain text", 1).unwrap(), None);
        assert_eq!(parse_todo_line("- regular bullet", 1).unwrap(), None);
        assert_eq!(parse_todo_line("- [?] unknown state", 1).unwrap(), None);
        assert_eq!(parse_todo_line("* [ ] wrong bullet", 1).unwrap(), None);
    }

    #[test]
    fn line_number_is_recorded() {
        let t = parse_todo_line("- [ ] a", 42).unwrap().unwrap();
        assert_eq!(t.line, 42);
    }
}
