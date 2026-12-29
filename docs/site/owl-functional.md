---
title: "OWL functional syntax"
description: "How graphfmt formats ontologies in OWL functional syntax: everything about one thing together, in one order and one layout, with your comments."
permalink: /owl-functional/
nav_order: 8
grapharch:
  subject: urn:graphfmt:website:page:owl-functional
---

# OWL functional syntax

You have this in `shop.ofn`:

```text
Prefix(owl:=<http://www.w3.org/2002/07/owl#>)
Prefix(rdfs:=<http://www.w3.org/2000/01/rdf-schema#>)
Prefix(ex:=<http://example.com/shop#>)
Ontology(<http://example.com/shop>
DisjointClasses(ex:Teapot ex:Jug ex:Cup)
SubClassOf(ex:Teapot ex:Pot)
# Only what is for sale.
Declaration(Class(ex:Teapot))
AnnotationAssertion(rdfs:label ex:Teapot "teapot"@en)
Declaration(ObjectProperty(ex:pours)) # since 2026
EquivalentClasses(ex:Teapot ObjectIntersectionOf(ObjectSomeValuesFrom(ex:pours ex:Tea) ex:Pot ObjectSomeValuesFrom(ex:hasPart ex:Lid)))
)
```

`graphfmt shop.ofn` makes this of it:

```text
Prefix(ex:=<http://example.com/shop#>)

Ontology(<http://example.com/shop>

# Only what is for sale.
Declaration(Class(ex:Teapot))
AnnotationAssertion(rdfs:label ex:Teapot "teapot"@en)
SubClassOf(ex:Teapot ex:Pot)
EquivalentClasses(
    ex:Teapot
    ObjectIntersectionOf(ex:Pot ObjectSomeValuesFrom(ex:hasPart ex:Lid) ObjectSomeValuesFrom(ex:pours ex:Tea))
)

Declaration(ObjectProperty(ex:pours)) # since 2026

DisjointClasses(ex:Cup ex:Jug ex:Teapot)
)
```

The [functional syntax](https://www.w3.org/TR/owl2-syntax/) writes an OWL ontology as a list of
axioms. Their order means nothing, so graphfmt chooses it. The same ontology always gives the same
file, and a small change is a small diff.

## The order

1. The prefixes, by name.
2. The address of the ontology, its imports and its annotations.
3. Everything about one class, property, datatype or individual, together. These groups are in the
   order of their full IRIs, with an empty line between them. In a group, the declaration comes
   first, then the labels and other annotations, and then the other axioms.
4. Everything about one individual without a name, such as `_:x`.
5. The axioms that are not about one thing, such as `DisjointClasses(ex:Cup ex:Jug ex:Teapot)`.

Where the order inside an axiom means nothing, it is sorted too: `ex:Teapot ex:Jug ex:Cup` above
became `ex:Cup ex:Jug ex:Teapot`. The parts of an `ObjectPropertyChain` stay in your order.

The [full rules](https://legra-ai.github.io/owl-canonical-form/order/) have a table with every axiom.

## The lines

An axiom is one line if it fits in 120 characters. If not, each of its parts gets a line of its
own, and so on for parts that are still too long. A text such as a definition is never divided, so
a line can be longer.

## What stays

- All axioms, names, texts and annotations.
- **The addresses of the ontology, its version and its imports**, always in full, as Protégé and
  ROBOT write them: `Ontology(<http://example.com/shop>`, also if a prefix fits.
- **Imports.** graphfmt never opens or fetches them, so it does not matter if one is missing.
- **Comments.** Each stays with its axiom, above it or at the end of its line. One between the parts
  of an axiom goes above it, because the parts can move. No comment becomes [a note](comments.md).
  If one has a character that changes the direction of the text, [graphfmt
  warns](canonical-layout.md#invisible-characters).

## What changes

**The prefixes.** Only those that the file uses are declared, as in [Turtle](canonical-layout.md). See
[below](#prefixes).

**Labels of individuals without a name.** Many programs give `_:genid7` another number each time
that they save. graphfmt makes a label from what the ontology says about the individual, such as
`_:c5f0e2a9d1b34c67`, so it stays the same.

**The prefixes `owl:`, `rdf:`, `rdfs:` and `xsd:`** are not declared. Every file has them, and OWL 2
does not allow to declare them again.

**The type of plain text.** `"teapot"^^xsd:string` becomes `"teapot"`, because both are the same
value. Two axioms that differ only in this are the same axiom.

**The type `rdf:PlainLiteral`.** `"teapot@en"^^rdf:PlainLiteral` becomes `"teapot"@en`, and
`"teapot@"^^rdf:PlainLiteral` becomes `"teapot"`, because this type keeps the language in the text.
Without a language tag at the end, as in `"jane.doe@example.com"^^rdf:PlainLiteral`, only the type
goes.

**Restrictions that name everything.** `ObjectMinCardinality(1 ex:hasPart owl:Thing)` becomes
`ObjectMinCardinality(1 ex:hasPart)`, and `rdfs:Literal` goes in the same way in
`DataMinCardinality(1 ex:price rdfs:Literal)`. OWL 2 says that both forms mean the same.

**What is there twice** is written once, and graphfmt tells you where:

```text
shop.ofn:12: note: this is already in the file above, and is written once
shop.ofn:15: note: an operand is twice in the same set, and is written once
```

Look at the second kind. Some programs read `DisjointClasses(ex:Cup ex:Cup ex:Jug)` as "no cup is a
cup", so that there can be no cups.

**What the OWL API generated** is left out. Protégé and ROBOT write their files with it, and it adds
comments that make no sense in another order:

```text
############################
#   Classes
############################

# Class: ex:Teapot (teapot)
```

graphfmt says how many there were. `--keep-comments` keeps them, and `--remove-comments` leaves out
all comments.

## Prefixes

```text
Ontology(<http://example.com/shop>
SubClassOf(<http://example.com/shop#Teapot> <http://example.com/shop#Pot>)
)
```

With the line `shop http://example.com/shop#` in your [`.namespaces` file](namespaces.md), this
becomes:

```text
Prefix(shop:=<http://example.com/shop#>)

Ontology(<http://example.com/shop>

SubClassOf(shop:Teapot shop:Pot)
)
```

A prefix comes [from the same places](namespaces.md#where-a-prefix-comes-from) as in Turtle: the file
itself, `.namespaces`, the well-known vocabularies, and if none of these has one, graphfmt makes one
and tells you. `--override-prefixes` lets `.namespaces` win over the file, and `graphfmt namespaces`
reads these files too.

- Every class, property, datatype and individual gets a prefix. The value of an annotation, such as
  a link to a web page, gets one only if one is declared.
- A prefix ends where the namespace ends, at a `#` or `/`. With
  `Prefix(CL:=<http://example.com/obo/CL_>)`, the name `CL:0000001` becomes `obo:CL_0000001`.
- The comments of a prefix that goes away move to the top of the file.

## What is refused

The file then stays as it was.

- **Rules (SWRL).** Protégé can add them to an ontology. They are not part of OWL 2, and graphfmt does
  not support them yet, so the file stays as it is:

  ```text
  shop.ofn:21:1: error: rules (SWRL) are not supported yet, so the file stays as it is
  ```

- **Every other axiom that OWL 2 does not have**, also with its line.
- **[`--base`](usage.md#relative-iris).** This syntax has only full IRIs.

## Files that end in .owl

Many ontologies have this syntax in an `.owl` file. graphfmt sees that, because the file starts with
`Prefix(` or `Ontology(`, and the file keeps its syntax. See [which syntax](usage.md#owl-files).

## Nothing is lost

Before graphfmt writes a file, it reads the new text again. It has to have every axiom, prefix and
comment that was read, or graphfmt stops, and the file stays as it was.

## Large files

The axioms are sorted in up to 256 MiB of memory, and on disk beyond that. One axiom has to fit in
64 MiB, with full IRIs and its comments.

## In your editor

[Your editor](editors.md) can format `.ofn` files when you save them, and shows where one is not valid.
The same goes for `.owl` files in this syntax.

## What does not work

- **Converting** from or to this syntax. We [plan that](planned.md).
