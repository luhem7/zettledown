# The Zettledown Format Specification

**Version 1.0**

Zettledown is a superset of Markdown for representing information as *cards* — the
digital equivalent of the index cards in a Zettelkasten. It adds four things to
Markdown, and nothing else:

1. **Cards** — demarcated blocks of content within a file.
2. **Metadata** — JSON attached to a card or to a single line.
3. **TODOs** — task-list items with four states and time-tracking metadata.
4. **Wikilinks** — `[[target]]` links that double as tags.

Everything between these markers is plain Markdown. A Zettledown file is a valid
Markdown file, renders acceptably in any Markdown viewer, and requires no special
tooling to read or write.

## Design goals

- **Type-friendly.** Every marker is chosen to be fast to type by hand. Card
  metadata is one character away from plain JSON.
- **Tooling-friendly.** Metadata is standard JSON, so editors, syntax
  highlighters, and every programming language can already handle it.
- **Extensible.** Metadata is schemaless. A handful of keys have defined
  meanings; everything else is yours.
- **Multiple cards per file.** Unlike systems where one file equals one note,
  Zettledown lets a single file (a daily journal, a meeting log) carry many
  addressable cards.
- **Stable.** Zettledown is intentionally small, and this specification
  describes a format already proven by years of daily use. Changes are
  expected to be rare and backward-compatible: minor versions may clarify or
  add, and a conforming document is never intended to stop conforming.
  Documents do not declare a version — the format is identified by its syntax
  alone.

## Terminology

The key words MUST, MUST NOT, SHOULD, and MAY are to be interpreted as described
in RFC 2119.

A **line** is a sequence of characters terminated by `\n`, `\r\n`, or the end of
the file. A **marker line** is a line whose content, after stripping trailing
whitespace, exactly equals the marker; marker lines MUST start at column 0 (no
leading whitespace).

---

## 1. Cards

A card is opened by a `===` marker line and closed by a `---` marker line:

```
===

z{{
    "id": "a637194f-2aac-4657-8074-b843f9ba249e",
    "started": "2024-02-18T09:36:00-05:00"
}}

The body of the card. Plain Markdown.

---
```

Rules:

- A card MUST begin with a `===` marker line and end with a `---` marker line.
- The first non-blank content after the `===` marker line MUST be the card's
  metadata block (see §2). Parsers SHOULD treat a card without a metadata block
  as invalid.
- Everything between the end of the metadata block and the closing `---` marker
  line is the card **body**, interpreted as Markdown.
- A `---` marker line inside a card *always* closes the card. To write a
  horizontal rule inside a card body, use `***` or `___` (both are standard
  Markdown). This is the price of an unambiguous grammar, and it is paid on
  purpose.
- Content outside of any card is permitted and is plain Markdown ("free text").
  Parsers MUST NOT treat it as an error.
- Cards MUST NOT nest. A `===` marker line inside an open card is invalid;
  parsers SHOULD report it and MAY recover by treating it as the start of a new
  card (implicitly abandoning the malformed one).

### 1.1 Card identity

- The metadata block of a card MUST contain an `"id"` key whose value is a
  string containing a UUID (RFC 4122). Version 4 (random) UUIDs are
  RECOMMENDED.
- Card ids MUST be unique within a collection of files that are processed
  together. Duplicate ids SHOULD be reported as errors.

---

## 2. Metadata

Metadata is attached with the `z{ }` wrapper around a JSON object:

```
z{{ "key": "value" }}
```

The wrapper is the two characters `z{` before the JSON object and the one
character `}` after it. The inner braces `{ ... }` are part of the JSON object
itself — which is why the delimiters read as `z{{` and `}}` in the common case.

Rules:

- The content between the wrapper characters MUST be a single valid JSON object
  (RFC 8259). Arrays, bare strings, and other top-level JSON values are not
  permitted.
- Parsers MUST parse the interior as JSON — *not* by searching for a closing
  delimiter. A conforming parser reads the JSON object from the first `{` after
  the `z` and finds its natural end. Consequently, string values containing `}`
  or `}}` and nested objects require **no escaping whatsoever**:

  ```
  z{{ "note": "braces }} in strings are fine", "nested": { "also": "fine" } }}
  ```

- The closing `}` of the wrapper MUST immediately follow the closing `}` of the
  JSON object, with no characters in between.
- An empty metadata block is written `z{{}}` or `z{{ }}` (both parse to the
  empty object).
- A **card metadata block** MAY span multiple lines. An **inline metadata
  block** (on a TODO or any other single line) MUST be on one line.

### 2.1 Well-known keys

All keys are optional except where §1.1 or §3 says otherwise. Consumers MUST
ignore keys they do not understand.

| Key         | Type   | Meaning                                            |
| ----------- | ------ | -------------------------------------------------- |
| `id`        | string | UUID identifying a card. Required on cards.        |
| `title`     | string | Human-readable title of the card.                  |
| `started`   | string | When the item was created / work began.            |
| `completed` | string | When the item was completed.                       |
| `canceled`  | string | When the item was canceled.                        |

Timestamps SHOULD be ISO 8601, specifically the RFC 3339 profile with a UTC
offset (e.g. `2024-02-18T09:36:00-05:00`). The date-only form `YYYY-MM-DD` is
also permitted. Metadata values are opaque strings to the format itself;
these forms are a conformance recommendation so that tools can sort and
compare reliably.

### 2.2 Namespaced keys

A `.` in a key name is a namespace separator. `people.professional.company_a`
is a key in the `people.professional` namespace, which is itself in the
`people` namespace. Tools SHOULD support matching by namespace prefix: a query
for `people.professional` matches any key that equals it or begins with
`people.professional.`.

A key whose value is `true` functions as a plain tag:

```
z{{ "people.professional.company_a": true }}
```

---

## 3. TODOs

A TODO is a Markdown list item whose content begins with a state box:

```
- [ ] Recorded (not started)
- [.] Started
- [x] Completed
- [/] Canceled
```

Rules:

- The syntax is `- [S] text`, where `S` is exactly one of space, `.`, `x`, `/`.
  The leading `-` bullet is part of the notation. Leading indentation is
  permitted (nested TODOs).
- A TODO MAY carry one inline metadata block, which MUST be on the same line.
  It SHOULD be the last thing on the line. Time-tracking uses the well-known
  keys from §2.1:

  ```
  - [x] Ship the v0.1 spec z{{ "started": "2024-02-15", "completed": "2024-02-18" }}
  ```

- TODOs are recognized both inside card bodies and in free text.

---

## 4. Wikilinks

A wikilink is `[[target]]`, where `target` is any non-empty text not containing
`]]` or a line break.

- Wikilinks do double duty: they are links *and* tags. A tag has no independent
  existence — it exists because something links to it.
- Targets MAY use namespaced form (§2.2): `[[people.professional.company_a]]`.
- Wikilinks are recognized inside card bodies and in free text. Occurrences
  inside code fences or inline code SHOULD NOT be treated as wikilinks.

---

## 5. Conformance

A **conforming parser**:

1. Recognizes cards, metadata, TODOs, and wikilinks as specified above.
2. Parses metadata interiors with a real JSON parser (§2).
3. Recovers from malformed cards: a malformed card SHOULD produce a diagnostic
   (with a line number) and MUST NOT prevent later cards in the same file from
   being parsed.
4. Treats everything else as opaque Markdown, byte-for-byte preserved.

A **conforming writer** emits files that parse cleanly under the rules above
and SHOULD pretty-print card metadata blocks (one key per line, indented).

## Appendix A — Grammar sketch

```
document       = *( card / free-line )
card           = card-open *blank-line metadata-block *body-line card-close
card-open      = "===" *WSP EOL                ; at column 0
card-close     = "---" *WSP EOL                ; at column 0
metadata-block = "z{" json-object "}"          ; json-object per RFC 8259
body-line      = any line that is not card-open / card-close
todo           = *WSP "- [" state "] " text [ inline-metadata ] EOL
state          = " " / "." / "x" / "/"
inline-metadata= "z{" json-object "}"          ; single line
wikilink       = "[[" 1*( not "]]" / EOL ) "]]"
```
