//! Parsing whole documents into cards, free-text TODOs, and wikilinks.

use std::collections::BTreeSet;
use std::fmt;

use uuid::Uuid;

use crate::card::Card;
use crate::metadata::find_metadata_block;
use crate::todo::{Todo, parse_todo_line};
use crate::wikilink;

/// A diagnostic produced while parsing. Issues never abort the parse; a
/// malformed card is skipped and parsing resumes at the next card (SPEC §5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Issue {
    /// 1-based line number the issue was detected on.
    pub line: usize,
    pub message: String,
}

impl fmt::Display for Issue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

/// A parsed Zettledown document.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Document {
    pub cards: Vec<Card>,
    /// TODOs found in free text, outside any card.
    pub todos: Vec<Todo>,
    /// Wikilink targets found in free text, outside any card.
    pub wikilinks: Vec<String>,
    pub issues: Vec<Issue>,
}

impl Document {
    /// Parses a document. This never fails: problems are collected as
    /// [`Issue`]s and everything parseable is returned.
    pub fn parse(source: &str) -> Document {
        let mut doc = Document::default();
        let lines: Vec<&str> = source.lines().collect();
        let mut in_fence = false;
        let mut i = 0;

        while i < lines.len() {
            if is_marker(lines[i], "===") && !in_fence {
                let open = i;
                // Scan for the closing `---`; a second `===` means the open
                // card was malformed and a new one starts (SPEC §1).
                let mut j = open + 1;
                while j < lines.len() && !is_marker(lines[j], "---") && !is_marker(lines[j], "===")
                {
                    j += 1;
                }
                if j < lines.len() && is_marker(lines[j], "---") {
                    doc.parse_card(&lines[open + 1..j], open + 1);
                    i = j + 1;
                } else {
                    doc.issues.push(Issue {
                        line: open + 1,
                        message: "card opened with `===` is never closed with `---`".to_string(),
                    });
                    i = j; // Either EOF, or the `===` that opens the next card.
                }
            } else {
                doc.parse_free_line(lines[i], i + 1, &mut in_fence);
                i += 1;
            }
        }
        doc
    }

    /// True if the document parsed without any issues.
    pub fn is_valid(&self) -> bool {
        self.issues.is_empty()
    }

    /// All TODOs, both free-text and inside cards, in document order.
    pub fn all_todos(&self) -> impl Iterator<Item = &Todo> {
        let mut todos: Vec<&Todo> = self
            .todos
            .iter()
            .chain(self.cards.iter().flat_map(|c| c.todos.iter()))
            .collect();
        todos.sort_by_key(|t| t.line);
        todos.into_iter()
    }

    /// Parses the content between a card's markers. `open_line` is the
    /// 1-based line number of the `===` marker.
    fn parse_card(&mut self, content_lines: &[&str], open_line: usize) {
        let content = content_lines.join("\n");
        let line_of = |byte: usize| open_line + 1 + content[..byte].matches('\n').count();

        let block = match find_metadata_block(&content, 0) {
            Some(Ok(block)) => block,
            Some(Err((z, e))) => {
                self.issues.push(Issue {
                    line: line_of(z),
                    message: e.to_string(),
                });
                return;
            }
            None => {
                self.issues.push(Issue {
                    line: open_line,
                    message: "card has no `z{{ ... }}` metadata block".to_string(),
                });
                return;
            }
        };
        if !content[..block.span.start].trim().is_empty() {
            self.issues.push(Issue {
                line: open_line + 1,
                message: "the first content of a card must be its metadata block".to_string(),
            });
            return;
        }

        let id = match block.json.get("id") {
            None => {
                self.issues.push(Issue {
                    line: line_of(block.span.start),
                    message: "card metadata is missing the required \"id\" key".to_string(),
                });
                return;
            }
            Some(value) => match value.as_str().map(Uuid::parse_str) {
                Some(Ok(id)) => id,
                _ => {
                    self.issues.push(Issue {
                        line: line_of(block.span.start),
                        message: format!("card \"id\" is not a valid UUID string: {value}"),
                    });
                    return;
                }
            },
        };
        if self.cards.iter().any(|c| c.id == id) {
            self.issues.push(Issue {
                line: line_of(block.span.start),
                message: format!("duplicate card id {id}"),
            });
            return;
        }

        let body = &content[block.span.end..];
        let body_first_line = line_of(block.span.end);
        let mut todos = Vec::new();
        let mut in_fence = false;
        for (k, line) in body.lines().enumerate() {
            let trimmed = line.trim_start();
            if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
                in_fence = !in_fence;
                continue;
            }
            if in_fence {
                continue;
            }
            match parse_todo_line(line, body_first_line + k) {
                Ok(Some(todo)) => todos.push(todo),
                Ok(None) => {}
                Err(e) => self.issues.push(Issue {
                    line: body_first_line + k,
                    message: format!("TODO has malformed inline metadata: {e}"),
                }),
            }
        }

        self.cards.push(Card {
            id,
            metadata: block.json,
            body: body.trim().to_string(),
            references: BTreeSet::from_iter(wikilink::extract_wikilinks(body)),
            todos,
            line: open_line,
        });
    }

    /// Handles one line of free text (outside any card).
    fn parse_free_line(&mut self, line: &str, line_no: usize, in_fence: &mut bool) {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            *in_fence = !*in_fence;
            return;
        }
        if *in_fence {
            return;
        }
        match parse_todo_line(line, line_no) {
            Ok(Some(todo)) => self.todos.push(todo),
            Ok(None) => {}
            Err(e) => self.issues.push(Issue {
                line: line_no,
                message: format!("TODO has malformed inline metadata: {e}"),
            }),
        }
        wikilink::scan_line(line, &mut self.wikilinks);
    }
}

/// True if `line` is a marker line: the marker at column 0, nothing after it
/// but trailing whitespace (SPEC "Terminology").
fn is_marker(line: &str, marker: &str) -> bool {
    line.trim_end() == marker
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::todo::TodoState;
    use serde_json::json;

    const ID_A: &str = "a637194f-2aac-4657-8074-b843f9ba249e";
    const ID_B: &str = "b637194f-2aac-4657-8074-b843f9ba249e";

    fn card(id: &str, title: &str) -> String {
        format!(
            "===\n\nz{{{{\n    \"id\": \"{id}\",\n    \"title\": \"{title}\"\n}}}}\n\nBody of {title}.\n\n---"
        )
    }

    #[test]
    fn empty_document() {
        let doc = Document::parse("");
        assert!(doc.is_valid());
        assert!(doc.cards.is_empty());
    }

    #[test]
    fn plain_markdown_is_not_an_error() {
        let doc = Document::parse("# Just a heading\n\nSome prose.\n");
        assert!(doc.is_valid());
        assert!(doc.cards.is_empty());
    }

    #[test]
    fn single_card() {
        let doc = Document::parse(&card(ID_A, "Test Card"));
        assert!(doc.is_valid(), "issues: {:?}", doc.issues);
        assert_eq!(doc.cards.len(), 1);
        let c = &doc.cards[0];
        assert_eq!(c.id.to_string(), ID_A);
        assert_eq!(c.title(), Some("Test Card"));
        assert_eq!(c.body, "Body of Test Card.");
        assert_eq!(c.line, 1);
    }

    #[test]
    fn multiple_cards() {
        let source = format!("{}\n{}", card(ID_A, "First"), card(ID_B, "Second"));
        let doc = Document::parse(&source);
        assert!(doc.is_valid(), "issues: {:?}", doc.issues);
        assert_eq!(doc.cards.len(), 2);
        assert_eq!(doc.cards[1].title(), Some("Second"));
    }

    #[test]
    fn free_text_around_cards_is_ignored() {
        let source = format!("intro prose\n{}\ntrailing prose", card(ID_A, "Card"));
        let doc = Document::parse(&source);
        assert!(doc.is_valid());
        assert_eq!(doc.cards.len(), 1);
        assert_eq!(doc.cards[0].line, 2);
    }

    #[test]
    fn malformed_metadata_is_skipped_with_issue() {
        let doc = Document::parse("===\nz{{ not json }}\n---");
        assert_eq!(doc.cards.len(), 0);
        assert_eq!(doc.issues.len(), 1);
        assert_eq!(doc.issues[0].line, 2);
    }

    #[test]
    fn mixed_valid_and_invalid_cards() {
        let source = format!(
            "===\ninvalid, no metadata\n---\n{}\n===\nz{{ \"broken\": }}\n---\n{}",
            card(ID_A, "Valid One"),
            card(ID_B, "Valid Two"),
        );
        let doc = Document::parse(&source);
        assert_eq!(doc.cards.len(), 2, "issues: {:?}", doc.issues);
        assert_eq!(doc.issues.len(), 2);
    }

    #[test]
    fn missing_id() {
        let doc = Document::parse("===\nz{{ \"title\": \"No id\" }}\n---");
        assert!(doc.cards.is_empty());
        assert!(doc.issues[0].message.contains("id"));
    }

    #[test]
    fn invalid_id() {
        for bad in [r#""id": "not-a-uuid""#, r#""id": 12345"#] {
            let doc = Document::parse(&format!("===\nz{{{{ {bad} }}}}\n---"));
            assert!(doc.cards.is_empty());
            assert!(doc.issues[0].message.contains("UUID"), "{}", doc.issues[0]);
        }
    }

    #[test]
    fn duplicate_ids_are_reported() {
        let source = format!("{}\n{}", card(ID_A, "One"), card(ID_A, "Two"));
        let doc = Document::parse(&source);
        assert_eq!(doc.cards.len(), 1);
        assert!(doc.issues[0].message.contains("duplicate"));
    }

    #[test]
    fn unclosed_card_at_eof() {
        let doc = Document::parse(&format!("===\nz{{{{ \"id\": \"{ID_A}\" }}}}\nbody"));
        assert!(doc.cards.is_empty());
        assert!(doc.issues[0].message.contains("never closed"));
    }

    #[test]
    fn second_open_marker_recovers() {
        let source = format!(
            "===\nz{{{{ \"id\": \"{ID_B}\" }}}}\n{}",
            card(ID_A, "Recovered")
        );
        let doc = Document::parse(&source);
        assert_eq!(doc.cards.len(), 1);
        assert_eq!(doc.cards[0].title(), Some("Recovered"));
        assert_eq!(doc.issues.len(), 1);
        assert_eq!(doc.issues[0].line, 1);
    }

    #[test]
    fn markers_must_be_at_column_zero() {
        // An indented `---` is body content, not a close marker, so this
        // card is unclosed. This is the price of the unambiguous grammar.
        let doc = Document::parse(&format!("===\nz{{{{ \"id\": \"{ID_A}\" }}}}\n  ---"));
        assert!(doc.cards.is_empty());
        assert!(doc.issues[0].message.contains("never closed"));
    }

    #[test]
    fn metadata_must_come_first() {
        let doc = Document::parse(&format!(
            "===\nsome body first\nz{{{{ \"id\": \"{ID_A}\" }}}}\n---"
        ));
        assert!(doc.cards.is_empty());
        assert!(doc.issues[0].message.contains("first content"));
    }

    #[test]
    fn card_collects_todos_and_wikilinks() {
        let source = format!(
            "===\nz{{{{ \"id\": \"{ID_A}\" }}}}\nSee [[topic.one]].\n- [x] Done z{{{{ \"completed\": \"2024-01-01\" }}}}\n- [ ] Pending\n---"
        );
        let doc = Document::parse(&source);
        assert!(doc.is_valid(), "issues: {:?}", doc.issues);
        let c = &doc.cards[0];
        assert!(c.references.contains("topic.one"));
        assert_eq!(c.todos.len(), 2);
        assert_eq!(c.todos[0].state, TodoState::Completed);
        assert_eq!(
            c.todos[0].metadata.get("completed").unwrap(),
            &json!("2024-01-01")
        );
        assert_eq!(c.todos[0].line, 4);
        assert_eq!(c.todos[1].line, 5);
    }

    #[test]
    fn free_text_todos_and_wikilinks() {
        let doc = Document::parse("- [.] In progress\nSee [[elsewhere]].\n");
        assert!(doc.is_valid());
        assert_eq!(doc.todos.len(), 1);
        assert_eq!(doc.todos[0].state, TodoState::Started);
        assert_eq!(doc.wikilinks, vec!["elsewhere"]);
    }

    #[test]
    fn all_todos_merges_in_document_order() {
        let source = format!(
            "- [ ] free first\n===\nz{{{{ \"id\": \"{ID_A}\" }}}}\n- [ ] in card\n---\n- [ ] free last"
        );
        let doc = Document::parse(&source);
        let texts: Vec<_> = doc.all_todos().map(|t| t.text.as_str()).collect();
        assert_eq!(texts, vec!["free first", "in card", "free last"]);
    }

    #[test]
    fn fenced_code_is_opaque() {
        let source = "```\n- [ ] not a todo\n===\n[[not a link]]\n```\n";
        let doc = Document::parse(source);
        assert!(doc.is_valid());
        assert!(doc.cards.is_empty());
        assert!(doc.todos.is_empty());
        assert!(doc.wikilinks.is_empty());
    }

    #[test]
    fn card_display_roundtrips() {
        let mut original = crate::card::Card::new();
        original
            .metadata
            .insert("title".to_string(), json!("Roundtrip"));
        original.body = "The body survives.".to_string();

        let doc = Document::parse(&original.to_string());
        assert!(doc.is_valid(), "issues: {:?}", doc.issues);
        let parsed = &doc.cards[0];
        assert_eq!(parsed.id, original.id);
        assert_eq!(parsed.metadata, original.metadata);
        assert_eq!(parsed.body, original.body);
    }
}
