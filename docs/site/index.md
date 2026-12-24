---
title: "graphfmt"
description: "A formatter for RDF and OWL files: one graph gives one document, so a small change to an ontology is a small diff."
permalink: /
nav_order: 1
grapharch:
  subject: urn:graphfmt:website:page:home
  hero: landing
  panel_sections: [what-it-does]
  feature_sections: [principles]
  card_icons:
    one-graph-one-document: {name: file-json, tone: primary}
    nothing-is-lost: {name: shield, tone: accent}
    safe-to-run: {name: layers, tone: primary}
    proven-on-fibo: {name: git-branch, tone: accent}
---

EKGF tool

# graphfmt

A formatter for RDF and OWL files. A small change to an ontology becomes a small diff.

Ontology editors save the same statements in different orders and layouts.
graphfmt always writes them in the same one, whichever editor saved the file.

[Why](why.md) [Install](install.md) [Usage](usage.md) [Source on GitHub](https://github.com/EKGF/graphfmt)

## What it does

```sh
graphfmt --fibo ontology.rdf
```

This reads `ontology.rdf`, puts its statements in a fixed order, and writes the
file back in a fixed layout. Run it again and nothing changes. graphfmt changes how
an ontology is written, not what it says, apart from
[three small changes to literals](fibo-layout.md#three-changes-to-literals), such as
spaces at the end of a label. It reports each of those.

graphfmt is at an early stage. It has not been released, so for now you build
it [from source](install.md). It has one layout, for RDF/XML: the one that the
Financial Industry Business Ontology (FIBO) uses. More is [planned](planned.md).

## Principles

### One graph, one document

The result depends on the statements in the file and the prefixes it declares.
It does not depend on their order, or on the labels of blank nodes.

### Nothing is lost

If the layout cannot say something that the file says, graphfmt stops, names the
statement, and leaves the file as it was. It never drops a statement.

### Safe to run

A file is replaced only when its new content is complete. A file that is
formatted already is not written at all.

### Proven on FIBO

290 of the 291 files that FIBO's own commit hook formats come out the same, byte
for byte, also after their statements were put in a random order.

## Learn more

- [Why format ontologies](why.md) shows what a noisy diff costs, with an example.
- [The FIBO layout](fibo-layout.md) describes the layout and its few exceptions.
- [CI and pre-commit](automation.md) keeps every file formatted without anyone
  having to think of it.
- [Contributing](contributing.md) says how graphfmt is built and tested.
