# Zettledown

**Markdown, plus cards.**

Zettledown is a superset of Markdown for card-based (Zettelkasten-style) notes. It adds just four things to Markdown:

1. **Cards**: demarcated, addressable blocks of content within a file
2. **Metadata**: plain JSON attached to a card or a single line
3. **TODOs**: task items with four states and time-tracking metadata
4. **Wikilinks**: `[[target]]` links that double as tags

A Zettledown file is a valid Markdown file. It renders fine in any Markdown viewer and needs no special tooling to read or write.

```markdown
# My daily journal (any Markdown, anywhere)

===

z{{
    "id": "a637194f-2aac-4657-8074-b843f9ba249e",
    "title": "Cards live inside ordinary files",
    "started": "2026-07-03T09:15:00-04:00",
    "topics": ["writing", "journal"]
}}

The body of a card is plain Markdown. Link and tag with [[wikilinks]].

- [x] Stateful TODOs, with time tracking z{{ "completed": "2026-07-03" }}
- [.] This one is in progress
- [ ] This one hasn't started
- [/] This one was canceled

---
```

## Why?

A *Zettelkasten* ("slip box") is Niklas Luhmann's note-taking method: small atomic cards, each with a unique id, each linking out to other cards. Luhmann kept his cards loose in boxes on purpose; every so often he'd pull a handful out, spread them across a table, and notice connections between cards he might never have seen otherwise. The insight lives in the network, not in
some folder hierarchy.

Zettledown is that idea as plain text. Even the card layout is a skeuomorph: on a physical card the main matter goes on the front and the metadata gets scribbled on the back, and a Zettledown card keeps that separation (the metadata ended up on *top* rather than the bottom because, after years of typing these, that's what worked for me: back-of-the-card purity lost to ergonomics :-) ).

- **One file, many notes.** Most tools decide one file = one note. Zettledown lets a daily journal or a meeting log carry many addressable cards, which is closer to how a physical slip box actually works.
- **Metadata is just JSON.** No bespoke syntax to learn, no YAML edge cases. Every language parses it, every editor highlights it, and the schema is yours: `z{{ "people.professional.ada": true }}` is a perfectly good tag. Also, keys treat `.` as a namespace separator, so tools can match by prefix (tag hierarchies for free).
- **No escaping, ever.** The delimiters read as `z{{ ... }}`, but parsers read the interior as real JSON instead of hunting for a closing delimiter; braces in strings and nested objects just work.

The full format definition lives in [SPEC.md](SPEC.md).

## The library

```rust
use zettledown::Document;

let doc = Document::parse(&std::fs::read_to_string("journal.md")?);

for card in &doc.cards {
    println!("{}: {}", card.id, card.title_or_id());
}
for todo in doc.all_todos() {
    println!("{} {}", todo.state, todo.text);
}
// Parsing never fails; problems become diagnostics with line numbers.
for issue in &doc.issues {
    eprintln!("journal.md:{}: {}", issue.line, issue.message);
}
```

## The CLI

```console
$ zettledown new                      # print a fresh card (new id + timestamp)
$ zettledown validate notes/          # check every .md file, exit non-zero on issues
$ zettledown cards notes/             # list all cards with ids and locations
$ zettledown todos notes/ --state started
```

Install with `cargo install zettledown`.

## Status

The **format** is stable at [spec version 1.0](SPEC.md), proven by several years of daily use before publication; changes will be rare and backward-compatible. The **crate** (parser + CLI) is 0.x while its API settles. Editor tooling (a VS Code extension with syntax highlighting and an LSP server) exists as a prototype and is the roadmap for what comes next.

## History

Having been a long time (10+ years) user of Personal Knowledge Management tools (Logseq, Obsidian, vim-wiki), I realised that plain Markdown was always too sparse for real knowledge work; meanwhile every knowledge management system that tried to fix that piled on too much special formatting (block refs, properties, queries, each with its own little syntax to learn). I wanted the middle path: a Zettelkasten with just a little structure I could easily remember and type manually.

The middle path worked for me. Back when I was studying up to become a data scientist, I ran everything through a Zettelkasten plus spaced repetition, and honestly it's the most effective way to learn hard material I've found (your mileage may vary, but I doubt by much).

So I built this and quietly dogfooded it for years as the foundation of a larger personal knowledge management system (PKMS) before deciding to release just the format + a rust based parser to the broader public.

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or
[MIT license](LICENSE-MIT) at your option.

Unless you explicitly state otherwise, any contribution intentionally
submitted for inclusion in this work by you, as defined in the Apache-2.0
license, shall be dual licensed as above, without any additional terms or
conditions.
