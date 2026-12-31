---
title: "Tested on real files"
description: "What the tests of graphfmt cover: the W3C test files, all of FIBO, five OBO ontologies, and random graphs."
permalink: /principles/tested-on-real-files/
nav_order: 17
grapharch:
  subject: urn:graphfmt:website:page:principle-tested-on-real-files
---

# Tested on real files

The tests cover the W3C's own test files, all of FIBO, a large financial ontology, and
five ontologies from biology and medicine.

## What is tested

| Files | How many |
| --- | --- |
| The valid Turtle files of the [W3C's RDF tests](https://github.com/w3c/rdf-tests) | 292 |
| The valid TriG files of the same tests | 292 |
| The valid N-Triples files of the same tests | 49 |
| The valid N-Quads files of the same tests | 60 |
| The valid RDF/XML files of the same tests | 153 |
| The RDF/XML files of [FIBO](https://github.com/edmcouncil/fibo) | 296 |
| Ontologies of the [OBO Foundry](https://obofoundry.org/): BFO, IAO, OBI, RO and SO | 5 |
| Ontologies in [OWL functional syntax](owl-functional.md): BFO, and the Cell and the Environment Ontology as their authors edit them | 3 |
| Random graphs with lists, cycles and nested blank nodes | 300 |

For each of them, the tests check that:

- the graph is the same before and after;
- formatting the result again changes nothing.

Two more RDF/XML files of the W3C have a triple term or a base direction without
`rdf:version="1.2"`. The W3C's rules leave that part out. graphfmt
[refuses these files](canonical-layout.md#what-rdfxml-has-no-meaning-for), so that nothing is lost.

The W3C also has tests for the canonical form of single lines. graphfmt gives the line that
each of them asks for, with labels of its own for blank nodes.

For FIBO, the OBO ontologies and the random graphs they also put the statements in random orders, and check
that the result is the same every time.

With `--fibo`, 290 of the 291 files that FIBO's own commit hook formats come out the same
as FIBO has them, byte for byte. [The FIBO layout](fibo-layout.md) explains the other one.

## Public files in OWL/XML and Manchester syntax

Before we released these two layouts, we ran graphfmt on public files from GitHub. These files are not
in the tests, because they belong to others.

| | OWL/XML | Manchester syntax |
| --- | --- | --- |
| Files | 3,979 | 147 |
| Formatted | 2,317 | 117 |
| Left alone, with an error | 1,662 | 30 |

A second run changed none of the formatted files. Of the OWL/XML files that were left alone, 1,142 have
[relative IRIs that programs read in two ways](owl-xml.md#relative-iris), and 139 have rules. Most of
the others are not valid. Of the Manchester files, four have rules, two have [a form that the standard
does not have](owl-manchester.md#what-is-refused), and the others are not valid.

We also opened the files with the OWL API, the library in Protégé and ROBOT, before and after. Every
Manchester file that it opened before, it opened after. In OWL/XML, it read the same axioms in 2,278
of 2,284 files; two of the others it could not read before either, and four are small test files.

## Why

Small examples only show the cases that we thought of. The W3C's files cover the unusual
corners of the syntax. FIBO and the OBO ontologies show what many authors do to an ontology
over many years.
Random graphs find what nobody would write by hand.

## Run them yourself

The tests run for every change to the code. [Contributing](contributing.md) says how to run
them on your own machine.
