---
title: "graphfmt"
description: "A formatter and converter for graph files. It works on any RDF: data, vocabularies, SHACL shapes and ontologies. A small change is a small diff."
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
    tested-on-real-files: {name: git-branch, tone: accent}
---

EKGF tool

# graphfmt

A formatter and converter for graph files. A small change to a graph becomes a small diff.

It works on any RDF: data, vocabularies, SHACL shapes and ontologies. It converts Turtle,
TriG, N-Triples, N-Quads, RDF/XML and [JSON-LD](json-ld.md) to each other, and web pages with
RDFa to any of them. It formats [Notation3](notation3.md) files with rules, and ontologies in all five
OWL 2 syntaxes of the W3C: RDF/XML, Turtle, [functional syntax](owl-functional.md), [OWL/XML](owl-xml.md) and
[Manchester syntax](owl-manchester.md). It also formats [OWL/JSON](owl-json.md), a draft that is not from
the W3C.

[Why](why.md) [Install](install.md) [Usage](usage.md) [Source on GitHub](https://github.com/EKGF/graphfmt)

## What it does

From this:

```turtle
@prefix schema: <http://schema.org/> .
@prefix shop: <https://shop.example/id/> .
@prefix old: <https://old.example/> .
shop:lamp schema:color "black"; a schema:Product;
      schema:name "Desk lamp" .
<https://shop.example/id/desk> schema:name "Standing desk" .
shop:lamp schema:offers [ schema:price 40; schema:priceCurrency "EUR" ] .
shop:desk a schema:Product .
```

`graphfmt products.ttl` makes this:

```turtle
PREFIX shop: <https://shop.example/id/>
PREFIX schema: <http://schema.org/>

shop:desk a schema:Product ;
    schema:name "Standing desk" ;
.

shop:lamp a schema:Product ;
    schema:color "black" ;
    schema:name "Desk lamp" ;
    schema:offers [
        schema:price 40 ;
        schema:priceCurrency "EUR"
    ] ;
.
```

Change the color of the lamp in any tool, format again, and the diff is one line:

```diff
 shop:lamp a schema:Product ;
-    schema:color "black" ;
+    schema:color "white" ;
     schema:name "Desk lamp" ;
```

To [convert a file](convert.md), name the new one: `graphfmt shop.rdf --output shop.ttl`.

## Principles

### [One graph, one document](principle-one-graph-one-document.md)

The same statements give the same file, whatever their order was. Only
[Notation3](notation3.md) files, with their rules, keep your order, and
[JSON-LD](json-ld.md) files keep their shape.

### [Nothing is lost](principle-nothing-is-lost.md)

What the layout cannot write is an error. Nothing is dropped silently.

### [Safe to run](principle-safe-to-run.md)

A file is replaced only when its new content is complete.

### [Tested on real files](principle-tested-on-real-files.md)

The tests cover the W3C's own test files and all of FIBO, a large financial ontology.

## Learn more

- [Why format graph files](why.md)
- [The canonical layout](canonical-layout.md), for Turtle, TriG, N-Triples, N-Quads and RDF/XML
- The layouts for [JSON-LD](json-ld.md) and [Notation3](notation3.md)
- The layouts for [OWL functional syntax](owl-functional.md), [OWL/XML](owl-xml.md),
  [OWL Manchester syntax](owl-manchester.md) and [OWL/JSON](owl-json.md)
- [RDF/XML in the FIBO layout](fibo-layout.md), with `--fibo`
- [Convert a file](convert.md)
- [CI and pre-commit](automation.md)
- [Editors](editors.md)
- [Planned features](planned.md)
- [Contributing](contributing.md)
