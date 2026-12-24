---
title: "The canonical layout"
description: "The layout that graphfmt writes for Turtle files: one order, one rule for long lines, and what happens to blank nodes and comments."
permalink: /canonical-layout/
nav_order: 6
grapharch:
  subject: urn:graphfmt:website:page:canonical-layout
---

# The canonical layout

This is the layout that graphfmt writes when you give no option:

```sh
graphfmt shop.ttl
```

*Canonical* means that there is one right way to write each graph. The order in the
file and the labels of blank nodes make no difference. It works for every Turtle
file: data, vocabularies, SHACL shapes and ontologies.

> **Turtle only, for now.** The canonical layout for RDF/XML is
> [planned](planned.md). Until then, an RDF/XML file needs
> [`--fibo`](fibo-layout.md).

## An example

```turtle
PREFIX ex: <http://example.com/shop#>
PREFIX xsd: <http://www.w3.org/2001/XMLSchema#>
PREFIX schema: <http://schema.org/>

ex:ada a schema:Person ;
    schema:name "Ada" ;
.

ex:order-7 a schema:Order ;
    schema:customer ex:ada ;
    schema:orderDate "2026-05-01"^^xsd:date ;
    schema:orderedItem
        [ a schema:OrderItem ;
            schema:orderQuantity 2 ;
            schema:orderedItem ex:teapot
        ] ,
        [ a schema:OrderItem ;
            schema:orderQuantity 6 ;
            schema:orderedItem ex:cup
        ] ;
.
```

Every property ends with `;`, and the full stop has a line of its own. So when you
add a property at the end, no other line changes.

## The rules

- **One order.** Ontologies come first, then the other subjects with an IRI, then
  blank nodes. In a subject, `rdf:type`, `rdfs:subClassOf`, `rdfs:label` and a few
  other properties come first. The rest is in the order of Unicode code points.
- **One rule for several values.** They stay on one line if that line has at most 120
  characters. Otherwise each value gets a line of its own. The same goes for types,
  and for the members of a list.
- **Blank nodes** are written where they are used. A blank node that is used twice, or
  that leads back to itself, needs a label. graphfmt makes it from the content of the
  node, such as `_:cac3f9a4563f626cd`. A change elsewhere in the file does not change it.
- **Prefixes** are declared only if the file uses them. [Namespaces](namespaces.md)
  says where they come from.
- **Values** never change. Strings always have double quotes, or `"""` if they have a
  line break.
- `VERSION "1.2"` appears only if the file uses something that is new in RDF 1.2.

The [full description](https://legra-ai.github.io/rdf-turtle-codec/docs/deterministic-serialization/#form-1-turtle-layout)
has every detail.

## Comments

Comments are not part of the graph, and the canonical layout does not have them yet.
graphfmt does not remove them silently. It refuses the file and tells where the first
comment is:

```text
shop.ttl:2:1: error: the document has 1 comment, which a graph cannot hold; --remove-comments formats it without them
```

If you do not need the comments, `--remove-comments` formats the file without them.
Keeping comments is [planned](planned.md).

## Not the same as RDFC-1.0

The W3C has a standard called
[RDF Dataset Canonicalization](https://www.w3.org/TR/rdf-canon/), or RDFC-1.0. It
makes a sorted list of statements for computers, to sign or compare. graphfmt writes
documents for people, to read, edit and review. The two do not replace each other.
