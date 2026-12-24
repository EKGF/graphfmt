---
title: "The canonical layout"
description: "Planned: a default layout for graphfmt that belongs to no particular ontology."
permalink: /canonical-layout/
nav_order: 6
grapharch:
  subject: urn:graphfmt:website:page:canonical-layout
---

# The canonical layout

> **Planned.** This layout does not exist yet. Today, use
> [the FIBO layout](fibo-layout.md) with `--fibo`.

graphfmt will have a layout of its own, which it writes when you give no option:

```sh
graphfmt ontology.rdf
```

For now, this command changes nothing. It stops with exit code 2:

```text
graphfmt: error: the default canonical form is not available yet; pass --fibo for the layout that rdf-toolkit 2.0 writes for FIBO
```

## What will stay the same

*Canonical* means that there is one right way to write each graph. The canonical
layout will keep the promises that `--fibo` makes now:

- the same statements and prefixes always give the same document;
- the order in the file and the labels of blank nodes make no difference;
- a statement is never dropped: what cannot be written is an error.

`--fibo` will stay. If you use it now, nothing changes for you.

## Not the same as RDFC-1.0

The W3C has a standard called
[RDF Dataset Canonicalization](https://www.w3.org/TR/rdf-canon/), or RDFC-1.0. It
makes a sorted list of statements for computers, to sign or compare. graphfmt writes
documents for people, to read, edit and review. The two do not replace each other.
