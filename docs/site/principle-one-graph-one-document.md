---
title: "One graph, one document"
description: "The same statements always give the same file. Why that matters, and what the result depends on."
permalink: /principles/one-graph-one-document/
nav_order: 14
grapharch:
  subject: urn:graphfmt:website:page:principle-one-graph-one-document
---

# One graph, one document

The same statements give the same file, whatever their order was.

## What it means

These two files say the same thing. One has a nested offer, the other a labelled one,
and nearly every line is different:

```turtle
@prefix ex: <http://example.com/shop#> .
@prefix schema: <http://schema.org/> .

ex:lamp a schema:Product ;
    schema:name "Desk lamp" ;
    schema:offers [ a schema:Offer ; schema:price 40 ] .
```

```turtle
@prefix schema: <http://schema.org/> .
@prefix ex: <http://example.com/shop#> .

_:b7 schema:price 40 .
ex:lamp schema:offers _:b7 .
ex:lamp schema:name "Desk lamp" .
_:b7 a schema:Offer .
ex:lamp a schema:Product .
```

graphfmt makes the same file from both, byte for byte:

```turtle
PREFIX ex: <http://example.com/shop#>
PREFIX schema: <http://schema.org/>

ex:lamp a schema:Product ;
    schema:name "Desk lamp" ;
    schema:offers [ a schema:Offer ;
        schema:price 40
    ] ;
.
```

## Why

A graph is a set of statements, and a set has no order. Every tool picks an order of its
own, and many make up new labels for blank nodes each time they save. If the formatter
let any of that through, the same graph would still have many files, and the
[noisy diffs](why.md) would stay.

So the order and the labels in your file are not used at all. graphfmt sorts by what
the statements say. A blank node that needs a label gets one made from its content.

## The exceptions: Notation3 and JSON-LD

[Notation3](notation3.md) files can have rules, and people read rules in the order that they
were written in. So graphfmt keeps that order, and the labels of blank nodes too. The layout
is the same for all, but two files with the same statements can still differ.

[JSON-LD](json-ld.md) files keep their context and their shape, because programs may read them
as plain JSON. graphfmt only sorts what has no order in JSON-LD.

## Ontologies in OWL functional syntax, OWL/XML, OWL Manchester syntax and OWL/JSON

An ontology is a set of axioms, so the same holds: the same axioms give [one
file](owl-functional.md) in each of the four syntaxes, whatever their order was. [OWL/JSON](owl-json.md) has two
forms, and a file keeps the one that it has.

## What else counts

The layout that you choose, the prefixes that the file declares, and your
[`.namespaces` files](namespaces.md). They decide how names are written, not what the
graph says.

Your comments too. They are not in the graph, so a remark
[becomes a note](comments.md), which is a new statement, and any other comment
[stays](canonical-layout.md#comments) with what it belongs to. If several belong
to the same thing, they stay in the order of the file.

[The canonical layout](canonical-layout.md) has the rules for the order.
