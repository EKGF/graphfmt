---
title: "OWL/JSON"
description: "How graphfmt formats ontologies in OWL/JSON: everything about one thing together, in one order and one layout, as one object or with a line for each axiom."
permalink: /owl-json/
nav_order: 8
grapharch:
  subject: urn:graphfmt:website:page:owl-json
---

# OWL/JSON

You have this in `shop.owj`:

```json
{
  "owlJson": "1",
  "prefixes": {
    "owl": "http://www.w3.org/2002/07/owl#",
    "ex": "http://example.com/shop#"
  },
  "ontology": "<http://example.com/shop>",
  "axioms": [
    { "DisjointClasses": ["ex:Teapot", "ex:Jug", "ex:Cup"] },
    { "SubClassOf": ["ex:Teapot", "ex:Pot"] },
    { "Class": "ex:Teapot" },
    { "ObjectProperty": "ex:pours" },
    { "EquivalentClasses": ["ex:Teapot", { "ObjectIntersectionOf": [
      { "ObjectSomeValuesFrom": ["ex:pours", "ex:Tea"] }, "ex:Pot",
      { "ObjectSomeValuesFrom": ["ex:hasPart", "ex:Lid"] }] }] }
  ]
}
```

`graphfmt shop.owj` makes this of it:

```json
{
  "owlJson": "1",
  "prefixes": {"ex": "http://example.com/shop#"},
  "ontology": "<http://example.com/shop>",
  "axioms": [
    {"Class": "ex:Teapot"},
    {"SubClassOf": ["ex:Teapot", "ex:Pot"]},
    {"EquivalentClasses": [
      "ex:Teapot",
      {"ObjectIntersectionOf": [
        "ex:Pot",
        {"ObjectSomeValuesFrom": ["ex:hasPart", "ex:Lid"]},
        {"ObjectSomeValuesFrom": ["ex:pours", "ex:Tea"]}
      ]}
    ]},

    {"ObjectProperty": "ex:pours"},

    {"DisjointClasses": ["ex:Cup", "ex:Jug", "ex:Teapot"]}
  ]
}
```

The order of the axioms means nothing, so graphfmt chooses it. The same ontology always gives the same
file, and a small change is a small diff.

## What OWL/JSON is

OWL/JSON writes the axioms of OWL 2 in JSON. It is not a standard: the W3C has five syntaxes for OWL 2,
and none of them is JSON. This one is
[a draft](https://github.com/legra-ai/owl-json-codec) that can still change. Protégé and ROBOT do not
read it. To exchange an ontology with others, use another syntax.

It is not [JSON-LD](json-ld.md), which writes a graph, and it is not the JSON of OBO Graphs. graphfmt
formats only OWL/JSON of version 1, as in `"owlJson": "1"`.

## The two forms

- **One object**, as above. Such a file is usually called `.owj`.
- **Lines**, usually in a file called `.owjl`. The first line has the header, and each axiom has a line
  of its own:

  ```json
  {"owlJson":"1","prefixes":{"ex":"http://example.com/shop#"},"ontology":"<http://example.com/shop>"}
  {"Class":"ex:Teapot"}
  {"SubClassOf":["ex:Teapot","ex:Pot"]}
  ```

A file keeps its form, whatever its name is. The order is the same in both.

## The order

It is the order of [OWL functional syntax](owl-functional.md#the-order): everything about one thing
together. In an object, there is an empty line between the groups. The form with lines cannot have
empty lines.

## The lines

In an object, a value is one line if it fits in 120 characters. If not, each of its parts gets a line of
its own, and so on for parts that are still too long. A text is never divided, so a line can be longer.

## What stays

- All axioms, names, texts and annotations.
- **Imports.** graphfmt never opens or fetches them, so it does not matter if one is missing.
- **The locations of an import**, in your order. If an import is there twice, it becomes one with the
  locations of both.

## What changes

**The prefixes.** Only those that the file uses are declared. They are [chosen as in functional
syntax](owl-functional.md#prefixes). `owl:`, `rdf:`, `rdfs:` and `xsd:` need no declaration.

**The addresses** of the ontology, its version and its imports are written in full.

**The type of plain text.** A `Literal` with the type `xsd:string` is written without it, because
both are the same value.

**Restrictions that name everything.** In an `ObjectMinCardinality`, the class `owl:Thing` goes, and
in a `DataMinCardinality` the datatype `rdfs:Literal`. The same holds for `Max` and `Exact`. [OWL 2
says](https://www.w3.org/TR/owl2-syntax/#Minimum_Cardinality) that a missing class means `owl:Thing`.

**Invisible characters** become codes, such as `\u200b` for a zero-width space. The value stays the same.
Codes for characters that you can see, such as `\u00e9`, become those characters.

**Labels of individuals without a name** are made from what the ontology says about them, so they
stay the same.

**What is there twice** is written once, and graphfmt tells you where.

## What is refused

The file then stays as it was.

- **Members and axioms that OWL/JSON does not have.** JSON has no comments, and a member such as
  `"comment"` would not be one. For `{"Class":"ex:Teapot","comment":"Ours"}` in the second line,
  graphfmt says:

  ```text
  shop.owjl:2:22: error: member "comment" is not allowed here (E05)
  ```

  The code, here `E05`, is that of the
  [draft](https://github.com/legra-ai/owl-json-codec/blob/main/spec/07-errors.md). To say something
  about an axiom, give it `annotations`.
- **Axioms in named graphs**, in a file with `"extensions": ["graph"]`. graphfmt does not support them
  yet.
- **Rules (SWRL)**. They are not part of OWL 2, and OWL/JSON has no way to write them.
- **[`--base`](usage.md#relative-iris).** This syntax has only full IRIs.

`--keep-comments` and `--remove-comments` make no difference here.

## Nothing is lost

Before graphfmt writes a file, it reads the new text again. It has to have every axiom, prefix and
location that was read, or graphfmt stops, and the file stays as it was.

## Large files

The axioms are sorted in up to 256 MiB of memory, and on disk beyond that. The header and each axiom
have to fit in 64 MiB, and their objects and arrays can nest 256 levels deep. Beyond that, graphfmt
stops with [exit code 6](exit-codes.md).

## In your editor

[Your editor](editors.md) can format `.owj` and `.owjl` files when you save them, and shows where one is
not valid. A `.json` file is taken for JSON-LD, so on the command line add `--syntax owl-json` for it.

## What does not work

- **Converting** from or to this syntax. We [plan that](planned.md).
