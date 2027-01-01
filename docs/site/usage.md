---
title: "Usage"
description: "How to format Turtle, TriG, N-Triples, N-Quads, RDF/XML, JSON-LD, Notation3, OWL functional syntax, OWL/XML, OWL Manchester syntax and OWL/JSON files with graphfmt, check them without changing them, and use standard input and output."
permalink: /usage/
nav_order: 4
grapharch:
  subject: urn:graphfmt:website:page:usage
---

# Usage

## Format files

```sh
graphfmt shop.ttl
```

graphfmt rewrites the file in place. You can name several files, and use the
wildcards of your shell:

```sh
graphfmt *.ttl
```

If all goes well, it prints nothing. A file that is formatted already is not
touched, so its modification time stays the same.

### Which layout

| File | Command | Layout |
| --- | --- | --- |
| Turtle | `graphfmt shop.ttl` | [The canonical layout](canonical-layout.md) |
| TriG | `graphfmt orders.trig` | [The canonical layout](canonical-layout.md#trig) |
| N-Triples and N-Quads | `graphfmt shop.nt orders.nq` | [The canonical layout](canonical-layout.md#n-triples-and-n-quads) |
| RDF/XML | `graphfmt shop.rdf` | [The canonical layout](canonical-layout.md#rdfxml) |
| JSON-LD | `graphfmt shop.jsonld` | [The layout for JSON-LD](json-ld.md) |
| Notation3 | `graphfmt rules.n3` | [The layout for Notation3](notation3.md) |
| OWL functional syntax | `graphfmt shop.ofn` | [The layout for OWL functional syntax](owl-functional.md) |
| OWL/XML | `graphfmt shop.owx` | [The layout for OWL/XML](owl-xml.md) |
| OWL Manchester syntax | `graphfmt shop.omn` | [The layout for OWL Manchester syntax](owl-manchester.md) |
| OWL/JSON | `graphfmt shop.owj shop.owjl` | [The layout for OWL/JSON](owl-json.md) |
| RDF/XML | `graphfmt --fibo ontology.rdf` | [The FIBO layout](fibo-layout.md) |

### Which syntax

The name of the file tells: `.ttl` is Turtle, `.trig` is TriG, `.nt` is N-Triples, `.nq`
is N-Quads, `.n3` is Notation3, `.jsonld` is JSON-LD, `.ofn` is OWL functional syntax, `.owx` is OWL/XML, `.omn` is OWL Manchester syntax, `.owj` and `.owjl` are OWL/JSON, and
`.rdf` and `.xml` are RDF/XML. For `.owl`, [the content tells](#owl-files). `.json` is JSON-LD if the file [looks like it](json-ld.md#files-that-end-in-json).
`.html`, `.htm` and `.xhtml` are web pages, which graphfmt can
[only read](convert.md#get-the-graph-of-a-web-page). If a name says something else, or
nothing, use `--syntax`:

```sh
graphfmt --syntax turtle data.txt
```

`--fibo` always reads RDF/XML, whatever the name.

### .owl files

An `.owl` file can be in several formats. graphfmt looks at how it starts, after blanks and lines with
`#`:

| The file starts with | It is |
| --- | --- |
| `<?xml`, `<!--` or `<rdf:RDF xmlns` | RDF/XML, or [OWL/XML](owl-xml.md) if the first element is its `Ontology` |
| `Prefix(` or `Ontology(` | [OWL functional syntax](owl-functional.md) |
| `Prefix:` or `Ontology:` | [OWL Manchester syntax](owl-manchester.md) |
| `@prefix`, `PREFIX`, `<http://example.com/shop>`, `[` or `_:shop` | Turtle |

The file keeps that format. If it starts with something else, graphfmt says so and leaves it alone:

```text
shop.owl:1:1: error: the start of the file does not tell its format: it is not RDF/XML, OWL/XML, OWL functional syntax, OWL Manchester syntax or Turtle. If it has another one, add --syntax
```

`--syntax` always wins. If you make a new file, as in `--output shop.owl`, it is RDF/XML.

Some `.owx` files are RDF/XML too. If the first element is `rdf:RDF`, graphfmt formats the file as
RDF/XML, with a note.

### All files in a directory

graphfmt takes files, not directories. In a Git repository, format all Turtle files
with:

```sh
git ls-files -z '*.ttl' | xargs -0 graphfmt
```

To leave some files out, name them in a
[`.namespaces` file](namespaces.md#leave-files-alone).

## Check files without changing them

```sh
graphfmt --check *.ttl
```

This writes nothing. It lists the files that would change, one on each line, and
ends with [exit code](exit-codes.md) 1 if there are any. Use it
[in CI](automation.md).

## Standard input and output

Without files, or with `-`, graphfmt reads from standard input and writes the
result to standard output. There is no file name, so tell the syntax:

```sh
graphfmt --syntax turtle < in.ttl > out.ttl
graphfmt --fibo < in.rdf > out.rdf
```

Do not send the output to the file that you read from: your shell empties it
before graphfmt starts. Use `graphfmt shop.ttl` for that.

## Files in another encoding

graphfmt reads RDF/XML in the encoding that the first line of the file names, such as
`ISO-8859-1`, `windows-1252` or `UTF-16`. It always writes UTF-8, with every character
kept:

| Before | After |
| --- | --- |
| `<?xml version="1.0" encoding="ISO-8859-1"?>` | `<?xml version="1.0" encoding="UTF-8"?>` |

graphfmt tells you so, once, because the file is in UTF-8 afterwards:

```text
ontology.rdf: note: the file is in ISO-8859-1; graphfmt writes UTF-8
```

`--check` lists such a file as one that would change. A byte that is no character in the
encoding of the file is an error with its place, and the file stays as it is.

[Web pages](convert.md#pages-in-another-encoding) are read in their own encoding too. All
other formats are always in UTF-8.

## Relative IRIs

`<lamp>` in Turtle and TriG, or `rdf:about="lamp"` in RDF/XML, is only the last part of an IRI. The
rest comes from the address of the file. graphfmt writes full IRIs, so that the graph stays
the same when the file moves. It takes the address from the file, if it has `@base`,
`BASE` or `xml:base`. If it has none, tell the address with `--base`:

```sh
graphfmt shop.ttl --base https://shop.example/products/catalog
```

`<lamp>` becomes `<https://shop.example/products/lamp>`, and `<#top>` becomes
`<https://shop.example/products/catalog#top>`, written with a prefix where possible. The new
file has no base, because it does not need one.

- Without any address, a relative IRI is an error, and the file stays as it is.
- A base in the file wins over `--base`. If it is relative itself, it is resolved against
  `--base`.
- `--base` is for one file at a time. `--fibo` does not take it: put `xml:base` in the file.
- [Notation3](notation3.md#what-stays-and-what-changes) and [JSON-LD](json-ld.md) files keep
  their relative IRIs when you format them, and N-Triples, N-Quads, [OWL functional
  syntax](owl-functional.md), [OWL Manchester syntax](owl-manchester.md) and [OWL/JSON](owl-json.md) files cannot have any, so graphfmt refuses `--base` for them. To
  [convert JSON-LD](json-ld.md#convert-json-ld), you can use it.
- In [an editor](editors.md), add the base to the file.
- In [OWL/XML](owl-xml.md#relative-iris), some relative IRIs have two meanings.
- [Web pages](convert.md#tell-the-address-of-the-page) need their address more often.

## What it prints

| Where | What |
| --- | --- |
| Standard output | The files that would change, with `--check`; or the document, when it reads standard input |
| Standard error | Errors; comments that [became notes](comments.md) or that the OWL API generated; warnings about [namespaces](namespaces.md); files that were left out; and, with `--fibo`, [changes to literals](fibo-layout.md#three-changes-to-literals) |

An error starts with the name of the file, and with the line and column if there
is one:

```text
ontology.rdf:2:3: error: invalid RDF/XML: expected a namespace-qualified name
```

## If something goes wrong

A file is replaced only when its new content is complete. After an error, the file
is as it was. graphfmt goes on with the other files, and reports each file that
failed.

## In your editor

`graphfmt lsp` is a language server: your editor starts it, and formats what you have open.
[Editors](editors.md) shows how.

## Large files

Files do not have to fit in memory. graphfmt sorts the statements in up to 256 MiB
of memory, and on disk beyond that, in the directory for temporary files. One
subject, with everything nested in it, has to fit in 64 MiB. Blank nodes can nest up to
512 levels deep. In Turtle, TriG, Notation3 and RDF/XML, all prefixes and their namespaces together can have
16 MiB.

[Notation3](notation3.md) keeps your order, so nothing is sorted, and one statement can be as
long as you like. The text waits on disk until graphfmt has checked it.

The same goes for [JSON-LD](json-ld.md), and what is sorted there is sorted on disk when it is
long. On Linux, we measured 178 MiB for a file of 5 GB with one very large node. One text or
name can have 16 MiB.

In [OWL functional syntax](owl-functional.md), [OWL/XML](owl-xml.md),
[OWL Manchester syntax](owl-manchester.md) and [OWL/JSON](owl-json.md), the axioms are sorted in the same way, and one axiom
has to fit in 64 MiB.

## Options

`graphfmt namespaces` has [its own page](namespaces.md#create-the-file), and so does
`graphfmt lsp`: [Editors](editors.md).

| Option | Meaning |
| --- | --- |
| `--fibo` | Write the RDF/XML layout that rdf-toolkit 2.0 writes for FIBO |
| `-o`, `--output <FILE>` | Write the result to this file, or to standard output with `-`: use this to [convert a file](convert.md) |
| `--to <SYNTAX>` | The syntax of the output, `turtle`, `trig`, `n-triples`, `n-quads`, `rdf-xml`, `json-ld`, `n3`, `owl-functional`, `owl-xml`, `owl-manchester` or `owl-json`, if its name does not tell |
| `--syntax <SYNTAX>` | Read `turtle`, `trig`, `n-triples`, `n-quads`, `rdf-xml`, `json-ld`, `n3`, `owl-functional`, `owl-xml`, `owl-manchester` or `owl-json`, whatever the name of the file. Not with `--fibo` |
| `--base <IRI>` | The address of the file that is read, for its [relative IRIs](#relative-iris). For one file. Not with `--fibo`, not for N-Triples, N-Quads, Notation3, OWL functional syntax, OWL Manchester syntax and OWL/JSON, and for JSON-LD only to [convert it](json-ld.md#convert-json-ld) |
| `--keep-comments` | Keep all comments; do not [make notes](comments.md) of remarks |
| `--remove-comments` | Leave out the [comments](canonical-layout.md#comments), and the processing instructions of XML |
| `--override-prefixes` | Use [the prefixes of the `.namespaces` files](namespaces.md#use-the-same-prefixes-everywhere) also where a file declares others. Not with `--fibo` |
| `--relative-iris <READING>` | How to read [relative IRIs in OWL/XML](owl-xml.md#relative-iris): `owl-api` or `w3c`. For other formats it changes nothing. Not with `--fibo` |
| `--check` | Write nothing; list the files that would change, and exit with code 1 if there are any |
| `-h`, `--help` | Print help |
| `-V`, `--version` | Print the version |
