---
title: "Comments"
description: "Nobody who uses your graph sees the comments in its file. graphfmt turns remarks into notes in the graph, and keeps all other comments."
permalink: /comments/
nav_order: 7
grapharch:
  subject: urn:graphfmt:website:page:comments
---

# Comments

You wrote this:

```turtle
PREFIX ex: <http://example.com/shop#>
PREFIX schema: <http://schema.org/>

# Discontinued in 2025, but people still ask for it.
ex:teapot a schema:Product ;
    schema:price 40 .
```

graphfmt makes this of it:

```turtle
PREFIX ex: <http://example.com/shop#>
PREFIX skos: <http://www.w3.org/2004/02/skos/core#>
PREFIX schema: <http://schema.org/>

ex:teapot a schema:Product ;
    schema:price 40 ;
    skos:editorialNote "Discontinued in 2025, but people still ask for it." ;
.
```

and says so:

```text
shop.ttl:4: note: this comment is now a skos:editorialNote of <http://example.com/shop#teapot>
```

> **Notes are published with your graph.** Before you format a file for the first time,
> remove remarks that are not meant for others, or use `--keep-comments`.

## Why

A comment is in the file, not in the graph. Whoever queries the graph, reads the
documentation made from it, or opens it in another tool never sees it. Most tools drop
comments when they save. But a remark like the one above is knowledge about the teapot, so
it belongs in the graph, where everybody can find it.

These notes are the only statements that graphfmt ever adds. The canonical layout changes
nothing else in the graph.

## What becomes a note

- A remark **directly above a subject that has an IRI**. It can be a product, a person, a
  shape or a class. Lines that follow one another are one note.
- A remark **at the top of the file**, if the file has exactly one `owl:Ontology`. The note
  is about that ontology. In Turtle, an empty line has to follow the remark. Without one,
  it can be about the first prefix.

The words stay as they are. Only the marks and the shared indentation go. If the subject
has the same note already, the comment is left out, and graphfmt says so.

## What stays a comment

| Comment | Example |
| --- | --- |
| Code | `# ex:lamp a schema:Product .` |
| A heading or a line | `##### Products #####` |
| An introduction to several things | `# The products of 2026:` or `# These are sold out` |
| Fewer than three words on every line | `# Teapots` |
| A licence or copyright text | `# Copyright 2026 The Example Shop` |
| A line for a program | `# vim: ts=4` |

These stay too, whatever they say:

- a comment with an empty line below it, because it can be about more than one subject;
- a comment on a property, a value or a prefix, or inside `[ ]` or `( )`;
- a comment at the end of a line, or at the end of the file;
- a comment above a subject without an IRI;
- a text of more than 64 KiB.

If in doubt, graphfmt keeps the comment, [with what it belongs
to](canonical-layout.md#comments).

## In your hands

| Option | Remarks | Other comments |
| --- | --- | --- |
| none | become notes | stay |
| `--keep-comments` | stay | stay |
| `--remove-comments` | go | go |

`--check` writes nothing. It lists what would become a note, and exits with code 1.

[The FIBO layout](fibo-layout.md#comments) makes no notes. It leaves all comments out, as
rdf-toolkit does.
