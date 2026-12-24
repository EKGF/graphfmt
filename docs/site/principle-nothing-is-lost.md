---
title: "Nothing is lost"
description: "graphfmt never drops anything silently. What a layout cannot write is an error, and the file stays as it was."
permalink: /principles/nothing-is-lost/
nav_order: 13
grapharch:
  subject: urn:graphfmt:website:page:principle-nothing-is-lost
---

# Nothing is lost

What the layout cannot write is an error. Nothing is dropped silently.

## What it means

This file starts with a comment. A graph has no place for comments, so graphfmt stops
and leaves the file as it was:

```text
shop.ttl:1:1: error: the document has 1 comment, which a graph cannot hold; --remove-comments formats it without them
```

You decide: remove the comment yourself, or pass `--remove-comments`. Keeping comments is
[planned](planned.md).

The same goes for statements. The [FIBO layout](fibo-layout.md) writes every blank node
inside the statement that uses it. Here two statements use the same one:

```text
shared.rdf: error: blank node _:m cannot be written inline: 2 statements refer to it: <http://example.com/shop#desk> <http://example.com/shop#maker>; <http://example.com/shop#lamp> <http://example.com/shop#maker>
```

## Why

A formatter runs on every commit, and nobody reads all of its output. If it dropped
something, you would find out months later, or never. An error is a nuisance today, but
you can act on it.

## The exception

`--fibo` makes [three small changes to literals](fibo-layout.md#three-changes-to-literals),
such as spaces at the end of a label, because that layout asks for them. It reports each
one. The canonical layout never changes a value.
