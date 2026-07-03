//! The [`Card`] type (SPEC §1) and its canonical text form.

use std::collections::BTreeSet;
use std::fmt;

use chrono::{DateTime, Local};
use serde_json::Value;
use uuid::Uuid;

use crate::metadata::Metadata;
use crate::todo::Todo;

/// A single Zettledown card.
#[derive(Debug, Clone, PartialEq)]
pub struct Card {
    /// The card's UUID, taken from the required `"id"` metadata key.
    pub id: Uuid,
    /// The full metadata object, including `id`.
    pub metadata: Metadata,
    /// The Markdown body between the metadata block and the closing `---`.
    pub body: String,
    /// Wikilink targets found in the body.
    pub references: BTreeSet<String>,
    /// TODOs found in the body.
    pub todos: Vec<Todo>,
    /// 1-based line number of the opening `===` in the source document.
    /// Zero for cards constructed programmatically.
    pub line: usize,
}

impl Card {
    /// Creates a fresh card with a random v4 UUID and a `started` timestamp.
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        let id = Uuid::new_v4();
        let mut metadata = Metadata::new();
        metadata.insert("id".to_string(), Value::String(id.to_string()));
        metadata.insert(
            "started".to_string(),
            Value::String(format_datetime(Local::now())),
        );
        Card {
            id,
            metadata,
            body: String::new(),
            references: BTreeSet::new(),
            todos: Vec::new(),
            line: 0,
        }
    }

    /// The card's `title` metadata value, if present and a string.
    pub fn title(&self) -> Option<&str> {
        self.metadata.get("title").and_then(Value::as_str)
    }

    /// The card's title, falling back to its id.
    pub fn title_or_id(&self) -> String {
        self.title()
            .map(str::to_string)
            .unwrap_or_else(|| self.id.to_string())
    }
}

/// Formats a timestamp in the conventional Zettledown form: RFC 3339 with a
/// UTC offset, e.g. `2024-11-12T14:30:00-05:00` (SPEC §2.1).
pub fn format_datetime(dt: DateTime<Local>) -> String {
    dt.to_rfc3339_opts(chrono::SecondsFormat::Secs, false)
}

impl fmt::Display for Card {
    /// Writes the card in canonical Zettledown form: `===`, a pretty-printed
    /// metadata block, the body, and `---`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let json = serde_json::to_string_pretty(&self.metadata).map_err(|_| fmt::Error)?;
        // Wrapper is `z{` + JSON + `}`; pretty JSON supplies the inner braces.
        writeln!(f, "===\n\nz{{{json}}}\n")?;
        let body = self.body.trim();
        if !body.is_empty() {
            writeln!(f, "{body}\n")?;
        }
        writeln!(f, "---")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    use serde_json::json;

    #[test]
    fn new_card_has_id_and_started() {
        let card = Card::new();
        assert_eq!(
            card.metadata.get("id").unwrap(),
            &json!(card.id.to_string())
        );
        assert!(card.metadata.contains_key("started"));
        assert!(card.references.is_empty());
        assert!(card.todos.is_empty());
    }

    #[test]
    fn title_fallback() {
        let mut card = Card::new();
        assert_eq!(card.title(), None);
        assert_eq!(card.title_or_id(), card.id.to_string());

        card.metadata.insert("title".to_string(), json!("A Title"));
        assert_eq!(card.title(), Some("A Title"));

        card.metadata.insert("title".to_string(), json!(42));
        assert_eq!(card.title(), None, "non-string titles are ignored");
    }

    #[test]
    fn datetime_format_is_rfc3339() {
        let dt = Local.with_ymd_and_hms(2024, 11, 12, 14, 30, 0).unwrap();
        let formatted = format_datetime(dt);
        assert!(formatted.starts_with("2024-11-12T14:30:00"));
        // Round-trips through a strict RFC 3339 parser, offset included.
        let parsed = DateTime::parse_from_rfc3339(&formatted).unwrap();
        assert_eq!(parsed, dt);
    }

    #[test]
    fn display_form() {
        let mut card = Card::new();
        card.body = "The body.".to_string();
        let text = card.to_string();
        assert!(text.starts_with("===\n\nz{{\n"));
        assert!(text.ends_with("\n---\n"));
        assert!(text.contains(&format!("\"id\": \"{}\"", card.id)));
        assert!(text.contains("The body."));
        // The wrapper contributes exactly one extra brace on each side.
        assert!(!text.contains("z{{{"));
        assert!(!text.contains("}}}"));
    }
}
