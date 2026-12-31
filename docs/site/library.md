---
title: "Use as a library"
description: "How to format Turtle, TriG, N-Triples, N-Quads and RDF/XML from a Rust program with the graphfmt crate."
permalink: /library/
nav_order: 14
grapharch:
  subject: urn:graphfmt:website:page:library
---

# Use as a library

This page is for Rust programmers. The formatter behind the command is a library
with the same behaviour.

```toml
[dependencies]
graphfmt = "0.0.3"
sort-governor = "0.4.23"
tokio = { version = "1", features = ["io-std", "macros", "rt-multi-thread"] }
```

`default-features = false` leaves out the [language server](editors.md) and the crates that
it needs.

The interface can still change. Cargo stays on this version until you name another one.

## The canonical layout

This program formats the Turtle document on standard input:

```rust
use {
    graphfmt::{
        CanonicalFormatter, CanonicalOptions, Comments, FormatBudget, PrefixPrecedence,
        ProjectLookup, Syntax, WriterSink,
    },
    sort_governor::{SorterConfig, SorterHandle, StaticPressure},
    std::sync::Arc,
};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Statements are sorted in up to 256 MiB of memory, and on disk beyond.
    let sorter = SorterHandle::spawn(
        SorterConfig::from_fd_limit(256),
        64,
        Arc::new(StaticPressure::new(256 * 1024 * 1024, 0)),
        std::env::temp_dir(),
    );
    let scratch = std::env::temp_dir();
    let formatter = CanonicalFormatter::new(sorter, scratch, FormatBudget::default());

    // The `.namespaces` files that count in the current directory.
    let folder = std::env::current_dir()?;
    let project = ProjectLookup::new().find(&folder).await?;

    let source = tokio::io::stdin();
    let syntaxes = (Syntax::Turtle, Syntax::Turtle);
    let options = CanonicalOptions {
        comments: Comments::ToNotes,
        precedence: PrefixPrecedence::DocumentFirst,
        base: None,
    };
    let mut document = formatter
        .prepare(source, None, syntaxes, &project, options)
        .await?;
    document.refuse_omissions()?;
    let mut notes = document.take_notes();
    while let Some(note) = notes.next().await? {
        eprintln!("line {} is now a note of <{}>", note.line(), note.subject());
    }
    let mut output = Vec::new();
    document.write(&mut WriterSink(&mut output)).await?;
    print!("{}", String::from_utf8(output)?);
    Ok(())
}
```

- `prepare` reads the source and chooses the prefixes. `syntaxes` has the syntax to read
  and the one to write: `Syntax::Turtle`, `Syntax::TriG`, `Syntax::NTriples`,
  `Syntax::NQuads`, `Syntax::RdfXml` or `Syntax::JsonLd`. If they differ, `lost_comments` tells
  which comments the new document cannot have, and a named graph is an error unless that is TriG,
  N-Quads or JSON-LD.
- `directed_comments` tells which comments [can look different from what they
  say](canonical-layout.md#invisible-characters).
- `Syntax::Html` and `Syntax::Xhtml` can only be read. `remarks` then tells whether the page
  has no statements, or [has JSON-LD that is not
  read](convert.md#get-the-graph-of-a-web-page).
- A document in `Syntax::JsonLd` cannot stay JSON-LD: that is refused with
  `FormatError::KeepsShape`. The `ProjectPrefixes` know the local copies of
  [contexts](json-ld.md#contexts-that-are-not-in-the-file). `needs_keyword` refuses JSON that
  does not [look like JSON-LD](json-ld.md#files-that-end-in-json).
- `Syntax::N3` is refused with `FormatError::NoGraph`, and `Syntax::OwlFunctional`, `Syntax::OwlXml`,
  `Syntax::OwlManchester` and `Syntax::OwlJson` with `FormatError::OnlyFormatted`. For now, only the command and the language server format
  [Notation3](notation3.md), [OWL functional syntax](owl-functional.md), [OWL/XML](owl-xml.md),
  [OWL Manchester syntax](owl-manchester.md), [OWL/JSON](owl-json.md), and
  [JSON-LD](json-ld.md) in its own shape.
- `base` is the address of the document, for its
  [relative IRIs](usage.md#relative-iris): `Some("https://example.com/file".parse()?)`. A
  base in the document wins. If an address is needed and there is none, `SourceError::unresolved`
  has the relative IRI. N-Triples and N-Quads cannot have relative IRIs, so a `base` for
  them is refused with `FormatError::UnusedBase`.
- A source is the bytes of a file, so RDF/XML is decoded from the encoding that its first
  line names. If your program has decoded the document already, for example because it is
  a `String`, give the formatter `FormatBudget::default().for_text()`. Else "é" can become
  "Ã©" without an error. Web pages name their encoding too, so the same goes for them.
  `remarks`, and `source_remarked` of a `ChangeObserver`, tell when the encoding changes.
- `PrefixPrecedence::ProjectFirst` lets the `.namespaces` files
  [win over the document](namespaces.md#use-the-same-prefixes-everywhere). `renames` then
  has the prefixes that change.
- `Comments` tells what happens to comments: `ToNotes` [makes notes](comments.md) of remarks,
  as the command does, and leaves out what the OWL API generated; `Keep` and `Remove` leave the graph as it is.
- Before you write anything, the `PreparedDocument` tells you about the prefixes
  (`prefixes`), and about what would be lost (`omissions`): the processing instructions of
  XML and, with `Comments::Remove`, the comments. Leave
  `refuse_omissions` out to write the document without them. `take_notes` has the comments
  that became notes, and `generated_comments` tells how many the OWL API had generated.
- `ProjectPrefixes::default()` stands for no `.namespaces` file.
- To create or update a `.namespaces` file, as `graphfmt namespaces` does, give each document
  to `survey` with one `NamespacesSurvey` (`new_survey` makes it), and ask that for its
  `plan`.
- `ProjectPrefixes::excluding` tells whether a file is to be left alone. The formatter
  does not ask this itself, because it does not know the name of the file.

## The FIBO layout

This program formats the RDF/XML document on standard input:

```rust
use {
    graphfmt::{ChangeObserver, FiboFormatter, FormatBudget, LiteralChange, WriterSink},
    sort_governor::{SorterConfig, SorterHandle, StaticPressure},
    std::{io, sync::Arc},
};

/// Prints each literal that the layout changes.
struct Print;

impl ChangeObserver for Print {
    async fn literal_changed(&mut self, change: &LiteralChange) -> io::Result<()> {
        eprintln!("changed a value of <{}>", change.property());
        Ok(())
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Statements are sorted in up to 256 MiB of memory, and on disk beyond.
    let sorter = SorterHandle::spawn(
        SorterConfig::from_fd_limit(256),
        64,
        Arc::new(StaticPressure::new(256 * 1024 * 1024, 0)),
        std::env::temp_dir(),
    );
    let formatter = FiboFormatter::new(sorter, FormatBudget::default());

    let source = tokio::io::stdin();
    let mut output = Vec::new();
    formatter
        .format(source, None, &mut WriterSink(&mut output), &mut Print)
        .await?;
    print!("{}", String::from_utf8(output)?);
    Ok(())
}
```

- `FiboFormatter` reads a source once, sorts its statements, and then writes. It is
  cheap to clone, and all clones share the memory of one sorter.
- `WriterSink` writes to any Tokio `AsyncWrite`. Implement `DocumentSink` to send the
  parts of the document somewhere else.
- `ChangeObserver` is told of each
  [literal that the layout changes](fibo-layout.md#three-changes-to-literals).
- `FormatBudget` sets the limits on memory and nesting.

## Errors

`format`, `prepare` and `write` return a `FormatError`. Its `exit_code` method gives the
[exit code](exit-codes.md) that the command would end with.

After an error, the sink may hold a part of the document. Write to a buffer or a
temporary file, as the command does, and use it only when the last call has succeeded.
