---
title: "Tested on real files"
description: "What the tests of graphfmt cover: the W3C test files, all of FIBO, and random graphs."
permalink: /principles/tested-on-real-files/
nav_order: 17
grapharch:
  subject: urn:graphfmt:website:page:principle-tested-on-real-files
---

# Tested on real files

The tests cover the W3C's own test files and all of FIBO, a large financial ontology.

## What is tested

| Files | How many |
| --- | --- |
| The valid Turtle files of the [W3C's RDF tests](https://github.com/w3c/rdf-tests) | 292 |
| The valid RDF/XML files of the same tests | 155 |
| The RDF/XML files of [FIBO](https://github.com/edmcouncil/fibo) | 296 |
| Random graphs with lists, cycles and nested blank nodes | 300 |

For each of them, the tests check that:

- the graph is the same before and after;
- formatting the result again changes nothing.

For FIBO and the random graphs they also put the statements in random orders, and check
that the result is the same every time.

With `--fibo`, 290 of the 291 files that FIBO's own commit hook formats come out the same
as FIBO has them, byte for byte. [The FIBO layout](fibo-layout.md) explains the other one.

## Why

Small examples only show the cases that we thought of. The W3C's files cover the unusual
corners of the syntax. FIBO shows what many authors do to an ontology over many years.
Random graphs find what nobody would write by hand.

## Run them yourself

The tests run for every change to the code. [Contributing](contributing.md) says how to run
them on your own machine.
