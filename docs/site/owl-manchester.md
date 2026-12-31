---
title: "OWL Manchester syntax"
description: "How graphfmt formats ontologies in OWL Manchester syntax: a frame for each name, in one order and one layout, with your comments."
permalink: /owl-manchester/
nav_order: 8
grapharch:
  subject: urn:graphfmt:website:page:owl-manchester
---

# OWL Manchester syntax

You have this in `shop.omn`:

```text
Prefix: owl: <http://www.w3.org/2002/07/owl#>
Prefix: ex: <http://example.com/shop#>
Ontology: <http://example.com/shop>
DisjointClasses: ex:Teapot, ex:Jug, ex:Cup
Class: ex:Teapot
    # Only what is for sale.
    SubClassOf: ex:Pot, ex:weight some xsd:decimal[<= 2.5]
    Annotations: rdfs:label "teapot"@en
DataProperty: ex:weight # since 2026
Class: ex:Pot
Class: ex:Jug
Class: ex:Cup
```

`graphfmt shop.omn` makes this of it:

```text
Prefix: ex: <http://example.com/shop#>

Ontology: <http://example.com/shop>

Class: ex:Cup

Class: ex:Jug

Class: ex:Pot

Class: ex:Teapot
    Annotations: rdfs:label "teapot"@en
    # Only what is for sale.
    SubClassOf: ex:Pot
    SubClassOf: ex:weight some xsd:decimal[<= 2.5]

DataProperty: ex:weight # since 2026

DisjointClasses: ex:Cup, ex:Jug, ex:Teapot
```

The [Manchester syntax](https://www.w3.org/TR/owl2-manchester-syntax/) writes an OWL ontology as a
list of frames: one for each class, property, datatype and individual, with what the ontology says
about it. Their order means nothing, so graphfmt chooses it. The same ontology always gives the same
file, and a small change is a small diff.

## The order

It is the order of [OWL functional syntax](owl-functional.md#the-order): the prefixes, the address of
the ontology with its imports and annotations, and then the frames, by full IRI, with an empty line
between them.

- **In a frame**, `Annotations:` comes first, and then `DisjointUnionOf:`. Some versions of the OWL API,
  which Protégé and ROBOT use, do not open a file with `DisjointUnionOf:` after `SubClassOf:` or
  another statement about the class.
- **A name of two kinds**, such as a class that is also an individual, has a frame for each. The
  annotations are in the first one.
- **An axiom about two names**, such as `DisjointWith: ex:Jug` in the frame of `ex:Cup`, is there once:
  in the frame of the first of the two names that has one.
- **An axiom about more names**, such as `DisjointClasses: ex:Cup, ex:Jug, ex:Teapot`, comes after the
  frames.

## The lines

Each statement is a line of its own, and its keyword is repeated. `SubClassOf: ex:Pot, ex:Ware`
becomes two lines, so a new one is one line in a diff. If a line does not fit in 120 characters, its
parts get lines of their own. A text is never divided, so a line can be longer.

## What stays

- All axioms, names, texts and annotations.
- **Empty frames**, such as `Class: ex:Jug`. They tell what a name is.
- **Imports.** graphfmt never opens or fetches them, so it does not matter if one is missing.
- **Comments.** Each stays with its line, above it or at its end. An indented comment below the last
  line of a frame stays in that frame. No comment becomes [a note](comments.md).

## What changes

**The prefixes.** Only those that the file uses are declared. They are [chosen as in functional
syntax](owl-functional.md#prefixes). The names of OWL 2 itself, such as `owl:Thing`, `rdfs:label` and
`xsd:decimal`, need no declaration.

**Short names.** `Teapot` becomes `:Teapot`. Both mean the name with the empty prefix.

**Addresses in annotations** are written in full, as in `rdfs:seeAlso <http://example.com/tea>`. The
OWL API reads nothing else there. The same goes for `Domain:` and `Range:` of an annotation property.

**Numbers.** `"1.5"^^xsd:decimal` becomes `1.5`, `"3"^^xsd:integer` becomes `3`, and `"2.5"^^xsd:float`
becomes `2.5f`. For a limit such as `xsd:double[>= 5]`, see [numbers in facets](#numbers-in-facets).

**Labels of individuals without a name** are made from what the ontology says about them, so they
stay the same.

**Keys** get commas: `HasKey: ex:street ex:number` becomes `HasKey: ex:street, ex:number`. See [commas in
a key](#commas-in-a-key).

**What is there twice** is written once, and graphfmt tells you where. Many programs write an axiom
about two names in the frame of each. That is one axiom too:

```text
shop.omn:22: note: this axiom about two names is already in the file above, and is written once
```

## What is refused

The file then stays as it was.

**A property without a frame.** `ex:weight some ex:Heavy` does not tell whether `ex:weight` is an
object or a data property. graphfmt does not guess:

```text
shop.omn:14:17: error: ex:weight is not declared in this file, so it is not clear whether it is an object or a data property
  graphfmt does not open imports. Add the frame that fits: `DataProperty: ex:weight` or `ObjectProperty: ex:weight`
```

**A frame for an inverse property**, such as `ObjectProperty: inverse (ex:pours)`. The standard does not
have it, but Protégé, ROBOT and other programs with the OWL API write it, as they do with [other
forms](#forms-that-only-some-programs-read). graphfmt does not support this one yet.

**A frame that no program opens**, such as `Class: ({ex:Lid} or {ex:Cup}) and ({ex:Red} or {ex:Blue})`. See
[the order after `Class:`](#the-order-after-class).

**A datatype with two definitions**, if all its frames have [annotations before the
name](#forms-that-only-some-programs-read). A frame has room for one definition, and graphfmt adds no
frame of its own. The message says which line to add.

**Rules (SWRL)**, which start with `Rule:`. They are not part of OWL 2, and graphfmt does not support
them yet.

**[`--base`](usage.md#relative-iris).** This syntax has only full IRIs.

## Forms that only some programs read

"Everything with a lid is a pot" has no place in the standard, but Protégé can write it. graphfmt
formats these two forms, and [commas in a key](#commas-in-a-key):

```text
Class: ex:hasPart some ex:Lid
    SubClassOf: ex:Pot

Class: Annotations: rdfs:comment "new" ex:Jug
```

The first is a frame about a class expression. The second has the annotations of the declaration, which
stand before the name. Not every program reads them, so graphfmt tells you:

```text
shop.omn:8: note: a class expression after `Class:`; the standard has only a name there. Programs with some versions of the OWL API, such as Protégé, read it, others do not
```

We tried three versions of the OWL API: 4.5.29 and 5.5.1 read both forms, and 5.1.20 reads neither. If
every program has to read your file, use [functional syntax](owl-functional.md), which has a standard form for
both.

### Commas in a key

A shop is known by its street and number together:

```text
Class: ex:Shop
    HasKey: ex:street, ex:number
```

The standard has only a space between the two. But none of the three versions of the OWL API that we tried
opens a file with a space there, and all three open it with a comma. So graphfmt reads both and always
writes commas, and tells you:

```text
shop.omn:12: note: a key with more than one property is written with commas, which the standard does not have; no version of the OWL API that we tried, the library in Protégé and ROBOT, reads it without them
```

A key with one property is the same in both. A program that follows the standard strictly can refuse the
commas. [Functional syntax](owl-functional.md) has a standard form, `HasKey(ex:Shop () (ex:street ex:number))`.

### The order after `Class:`

The parts of `ex:Pot and ex:Red` are sorted, as everywhere. But no version of the OWL API that we tried
opens this file:

```text
Class: ({ex:Lid} or ex:Pot) and ex:Red
    SubClassOf: ex:Ware
```

It stumbles over a frame that starts with two brackets, with `({`, or with `(inverse`. So graphfmt puts
the first part that it can open in front:

```text
Class: ex:Red and ({ex:Lid} or ex:Pot)
    SubClassOf: ex:Ware
```

The meaning is the same. Only a frame that would not open gets this order, so the same expression can
have another order elsewhere in the file, such as after `SubClassOf:`. If no order helps, graphfmt
refuses the file. A class with a name for one of the parts then helps.

### Annotations with a language

```text
shop.omn:11: warning: no version of the OWL API that we tried, the library in Protégé and ROBOT, opens a file with a language or a datatype in the annotations before ex:Jug; one more line such as `Class: ex:Jug` helps
```

This is about `Class: Annotations: rdfs:comment "new"@en ex:Jug`. graphfmt formats the file, and does
not add the line itself. The message has the frame that helps, such as `ObjectProperty: ex:pours` for an
object property. If the file has a frame `Class: ex:Jug` too, both stay, and there is no warning.

## Numbers in facets

"At least 5 kilos" is a limit, or facet, on a datatype:

```text
Datatype: ex:Heavy
    EquivalentTo: xsd:double[>= 5]
```

By the standard, `5` and `"5"^^xsd:integer` are the same here: an integer. But the OWL API, the library in
Protégé and ROBOT, reads `5` as a double, because of the `xsd:double` before it, and only the one with
quotes as an integer. It does the same with the number in `xsd:string[length 5]`. So graphfmt keeps what
your file has, and every program reads the same as before.

If a file has both, all are written without quotes, and graphfmt tells you which lines had them:

```text
shop.omn:14: warning: this file has numbers in facets with quotes and without, as in `xsd:double[>= 5]`, and all are written without. The standard makes no difference, but programs with the OWL API, such as Protégé, then read another datatype in lines 14 and 22
```

It names at most 20 lines, and how many more there are.

## Names without a frame

```text
shop.omn:6: warning: ex:Ware and 2 other names have no frame in this file, so some versions of Protégé do not open it; a line that says what it is helps, such as `Class: ex:Ware` for a class
```

graphfmt formats this file, because the standard allows it. But the OWL API, and so Protégé, needs a
frame for each name to know what it is. There is no warning if the file has an `Import:`, because the
frame can be there.

## Files that end in .owl

Some ontologies have this syntax in an `.owl` file. graphfmt sees that, because the file starts with
`Prefix:` or `Ontology:`, and the file keeps its syntax. See [which syntax](usage.md#owl-files).

## Nothing is lost

Before graphfmt writes a file, it reads the new text again. It has to have every axiom, prefix and
comment that was read, or graphfmt stops, and the file stays as it was.

## Large files

The axioms are sorted in up to 256 MiB of memory, and on disk beyond that. One axiom has to fit in
64 MiB, with full IRIs and its comments. The file is read twice, because a property can have its frame
at the end. So if it is large, graphfmt keeps a copy on disk while it works. The names of the
properties stay in memory.

## In your editor

[Your editor](editors.md) can format `.omn` files when you save them, and shows where one is not valid.
The same goes for `.owl` files in this syntax.

## What does not work

- **Converting** from or to this syntax. We [plan that](planned.md).
