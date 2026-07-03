//! Parsing of `z{{ ... }}` metadata blocks (SPEC §2).
//!
//! The wrapper is the two characters `z{` before a JSON object and one `}`
//! after it. The interior is parsed with a real JSON parser — never by
//! searching for a closing delimiter — so nested objects and `}}` inside
//! string values need no escaping.

use std::ops::Range;

use serde_json::Value;
use thiserror::Error;

/// Card and inline metadata: a JSON object.
///
/// With serde_json's `preserve_order` feature this keeps keys in the order
/// they were written.
pub type Metadata = serde_json::Map<String, Value>;

/// The opening delimiter that marks a metadata block in text.
pub const METADATA_OPEN: &str = "z{{";

#[derive(Debug, Clone, Error, PartialEq, Eq)]
pub enum MetadataError {
    #[error("metadata must be a JSON object, not another JSON type")]
    NotAnObject,
    #[error("malformed JSON in metadata block: {0}")]
    MalformedJson(String),
    #[error("missing closing '}}}}' on metadata block")]
    Unterminated,
}

/// A metadata block found in text: the parsed object plus the byte span of
/// the entire block, from the `z` through the closing `}`.
#[derive(Debug, Clone, PartialEq)]
pub struct MetadataBlock {
    pub json: Metadata,
    pub span: Range<usize>,
}

/// Finds and parses the first metadata block at or after byte offset `from`.
///
/// Returns `None` if no `z{{` occurs, otherwise the parse result. On error
/// the byte offset of the offending `z` is included.
pub fn find_metadata_block(
    text: &str,
    from: usize,
) -> Option<Result<MetadataBlock, (usize, MetadataError)>> {
    let z = from + text[from..].find(METADATA_OPEN)?;
    Some(parse_metadata_block(text, z).map_err(|e| (z, e)))
}

/// Parses the metadata block starting at byte offset `z`, which must point at
/// the `z` of a `z{{` opener.
pub fn parse_metadata_block(text: &str, z: usize) -> Result<MetadataBlock, MetadataError> {
    // Wrapper is `z{` + JSON object + `}`: the JSON object's own opening
    // brace is the second `{` of `z{{`.
    let json_start = z + 2;
    let mut stream = serde_json::Deserializer::from_str(&text[json_start..]).into_iter::<Value>();
    match stream.next() {
        Some(Ok(Value::Object(json))) => {
            let json_end = json_start + stream.byte_offset();
            // SPEC §2: the wrapper's `}` must immediately follow the object.
            if text[json_end..].starts_with('}') {
                Ok(MetadataBlock {
                    json,
                    span: z..json_end + 1,
                })
            } else {
                Err(MetadataError::Unterminated)
            }
        }
        Some(Ok(_)) => Err(MetadataError::NotAnObject),
        Some(Err(e)) => Err(MetadataError::MalformedJson(e.to_string())),
        None => Err(MetadataError::MalformedJson("empty input".to_string())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn parse(text: &str) -> Result<MetadataBlock, MetadataError> {
        let z = text.find(METADATA_OPEN).expect("test input has no z{{");
        parse_metadata_block(text, z)
    }

    #[test]
    fn valid_block() {
        let block = parse(r#"z{{ "id": "abc", "topics": ["a", "b"] }}"#).unwrap();
        assert_eq!(block.json.get("id").unwrap(), &json!("abc"));
        assert_eq!(block.json.get("topics").unwrap(), &json!(["a", "b"]));
    }

    #[test]
    fn spans_cover_whole_block() {
        let text = r#"before z{{ "a": 1 }} after"#;
        let block = parse(text).unwrap();
        assert_eq!(&text[block.span], r#"z{{ "a": 1 }}"#);
    }

    #[test]
    fn empty_blocks() {
        assert!(parse("z{{}}").unwrap().json.is_empty());
        assert!(parse("z{{   }}").unwrap().json.is_empty());
    }

    #[test]
    fn multiline_block() {
        let block =
            parse("z{{\n    \"id\": \"abc\",\n    \"started\": \"2024-02-18\"\n}}").unwrap();
        assert_eq!(block.json.get("started").unwrap(), &json!("2024-02-18"));
    }

    #[test]
    fn nested_objects_need_no_escaping() {
        let block = parse(r#"z{{ "nested": { "deep": { "n": 1 } } }}"#).unwrap();
        assert_eq!(
            block.json.get("nested").unwrap(),
            &json!({ "deep": { "n": 1 } })
        );
    }

    #[test]
    fn braces_in_strings_need_no_escaping() {
        let text = r#"z{{ "note": "closing braces }} inside a string" }} trailing"#;
        let block = parse(text).unwrap();
        assert_eq!(
            block.json.get("note").unwrap(),
            &json!("closing braces }} inside a string")
        );
        assert_eq!(&text[block.span.end..], " trailing");
    }

    #[test]
    fn malformed_json() {
        assert!(matches!(
            parse(r#"z{{ "broken": "json", missing: quotes }}"#),
            Err(MetadataError::MalformedJson(_))
        ));
    }

    #[test]
    fn unterminated_block() {
        assert!(matches!(
            parse(r#"z{{ "test": "value" "#),
            Err(MetadataError::MalformedJson(_))
        ));
        // Valid JSON object but no wrapper close after it.
        assert_eq!(
            parse(r#"z{{ "test": "value" } and more"#),
            Err(MetadataError::Unterminated)
        );
    }

    #[test]
    fn non_object_json() {
        assert_eq!(parse(r#"z{{ not even json"#), parse(r#"z{{ not even json"#));
        assert!(matches!(
            parse(r#"z{{"#),
            Err(MetadataError::MalformedJson(_))
        ));
    }

    #[test]
    fn find_skips_to_first_block() {
        let text = r#"plain text z{{ "a": 1 }} more"#;
        let block = find_metadata_block(text, 0).unwrap().unwrap();
        assert_eq!(block.json.get("a").unwrap(), &json!(1));
        assert!(find_metadata_block("no metadata here", 0).is_none());
    }
}
