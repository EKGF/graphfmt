---
title: "Nothing is lost"
description: "graphfmt never drops anything silently. What a layout cannot write is an error, and the file stays as it was."
permalink: /principles/nothing-is-lost/
nav_order: 15
grapharch:
  subject: urn:graphfmt:website:page:principle-nothing-is-lost
---

# Nothing is lost

What the layout cannot write is an error. Nothing is dropped silently.

## What it means

Comments are not part of a graph, but nothing that a person wrote is lost. A remark about a
subject [becomes a note in the graph](comments.md), and every other comment
[stays](canonical-layout.md#comments) with what it belongs to:

```turtle
ex:lamp a schema:Product ;
    schema:price 40 ; # in euros
    skos:editorialNote "People buy it for their desk." ;
.
```

These notes are the only statements that graphfmt adds, and it reports each one.

One kind of comment goes: what the OWL API [generated](comments.md#what-the-owl-api-generated-is-left-out),
because nobody wrote it. graphfmt says how many, and `--keep-comments` keeps them.

It counts the comments: if one had no place in the new file, that would be an error. To
leave them out, say so with `--remove-comments`.

Statements cannot go missing either. The [FIBO layout](fibo-layout.md) writes every blank
node inside the statement that uses it. Here two statements use the same one, so graphfmt
stops and leaves the file as it was:

```text
shared.rdf: error: blank node _:m cannot be written inline: 2 statements refer to it: <http://example.com/shop#desk> <http://example.com/shop#maker>; <http://example.com/shop#lamp> <http://example.com/shop#maker>
```

## Why

A formatter runs on every commit, and nobody reads all of its output. If it dropped
something, you would find out months later, or never. An error is a nuisance today, but
you can act on it.

## The exceptions

`--fibo` does what rdf-toolkit does, and reports it:

- It makes [three small changes to literals](fibo-layout.md#three-changes-to-literals),
  such as spaces at the end of a label. The canonical layout never changes a value.
- It leaves out [comments](fibo-layout.md#comments):

```text
ontology.rdf:2: warning: the --fibo layout leaves out 3 comments
```
