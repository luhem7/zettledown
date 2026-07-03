//! Parser for [Zettledown](https://github.com/luhem7/zettledown), a Markdown
//! superset for card-based (Zettelkasten-style) notes.
//!
//! Zettledown adds four things to Markdown — cards, JSON metadata, stateful
//! TODOs, and wikilinks — and nothing else. See `SPEC.md` for the format
//! specification.
//!
//! # Example
//!
//! ```
//! use zettledown::Document;
//!
//! let source = r#"===
//!
//! z{{
//!     "id": "a637194f-2aac-4657-8074-b843f9ba249e",
//!     "title": "My first card",
//!     "topics.example": true
//! }}
//!
//! Anything here is plain Markdown. See also [[another.card]].
//!
//! - [x] Parse a card z{{ "completed": "2026-07-03" }}
//!
//! ---"#;
//!
//! let doc = Document::parse(source);
//! assert!(doc.is_valid());
//!
//! let card = &doc.cards[0];
//! assert_eq!(card.title(), Some("My first card"));
//! assert!(card.references.contains("another.card"));
//! assert_eq!(card.todos[0].text, "Parse a card");
//! ```

mod card;
mod document;
mod metadata;
mod todo;
mod wikilink;

pub use card::{Card, format_datetime};
pub use document::{Document, Issue};
pub use metadata::{Metadata, MetadataBlock, MetadataError, find_metadata_block};
pub use todo::{Todo, TodoState, parse_todo_line};
pub use wikilink::extract_wikilinks;
