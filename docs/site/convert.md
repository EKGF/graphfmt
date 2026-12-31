---
title: "Convert a file"
description: "Turn a Turtle, TriG, N-Triples, N-Quads, RDF/XML or JSON-LD file into another of these formats, with the comments where the format has them. Get the graph of a web page as Turtle."
permalink: /convert/
nav_order: 9
grapharch:
  subject: urn:graphfmt:website:page:convert
---

# Convert a file

```sh
graphfmt shop.rdf --output shop.ttl
```

This reads RDF/XML and writes Turtle. The names of the files tell the syntax. `shop.rdf`
stays as it is; `shop.ttl` is new, or replaced if it exists. The other way works too:

```sh
graphfmt shop.ttl --output shop.rdf
```

Every format that graphfmt writes can become every other one. The new file is in
[the canonical layout](canonical-layout.md), so formatting it again changes nothing.

[Notation3](notation3.md) files are formatted but not converted, because the other formats
cannot say what a rule says. [OWL functional syntax](owl-functional.md), [OWL/XML](owl-xml.md),
[OWL Manchester syntax](owl-manchester.md) and [OWL/JSON](owl-json.md) files are not converted yet.

[JSON-LD](json-ld.md) files can become every other format, and every other format can [become
JSON-LD](json-ld.md#make-json-ld). JSON-LD has a layout of its own.

## Standard input and output

`--to` tells the syntax when no name does:

```sh
graphfmt --syntax rdf-xml --to turtle < in.rdf > out.ttl
graphfmt shop.rdf --to turtle --output -
```

## Get the graph of a web page

A web page can have statements in its attributes. That is called RDFa. graphfmt writes
them to a file of their own:

```sh
graphfmt shop.html --output shop.ttl
```

`.html` and `.htm` files are read as HTML, and `.xhtml` files as XML. For standard input,
use `--syntax html` or `--syntax xhtml`.

### Tell the address of the page

A file does not say where it was published. Many pages need that address: those with a
relative link in a statement, such as `tour.jpg`, and those with a `vocab`, as in
`vocab="https://schema.org/"`. Without it, graphfmt stops with an error at the first place
that needs it. Give it with `--base`:

```sh
graphfmt shop.html --base https://shop.example/lamps --output shop.ttl
```

The page can also have the address itself, in `<base href="https://shop.example/lamps">`.
That one wins over `--base`. Relative links that are not in a statement do not matter.

`--base` is for one page at a time. It works for the other formats too: see
[Relative IRIs](usage.md#relative-iris).

### Pages in another encoding

graphfmt reads a page in the encoding that it names: an HTML page in
`<meta charset="windows-1252">`, and an XHTML page in its first line. A page that names none
is read as UTF-8. The new file is in UTF-8, with every character kept.

A byte that is no character in that encoding is an error with its place:

```text
shop.html:12:31: error: invalid UTF-8 at line 12, byte 604
```

Often the page is then in windows-1252 and does not say so. Add
`<meta charset="windows-1252">` at the start of its `<head>`, or save the page as UTF-8.

In HTML, `ISO-8859-1` means windows-1252, as in browsers.

### What is not converted

Only the graph is converted, not the text of the page or its comments. This works in one
direction: graphfmt never changes or writes a web page.

- **JSON-LD is not read.** Many pages have their statements in
  `<script type="application/ld+json">`. graphfmt warns you, and tells where the first of
  these scripts is:

  ```text
  shop.html:7: warning: the JSON-LD in this script is not read; graphfmt reads only the RDFa of a page
  ```

- **A page without RDFa** gives an empty file, also with a warning.
- **Large pages.** A page can have up to 64 MiB.

## Keep two files in step

If you publish both files, check in CI that the second still belongs to the first:

```sh
graphfmt --check shop.ttl --output shop.rdf
```

This writes nothing. It prints `shop.rdf` and exits with code 1 if the file is missing or
out of date.

## What can go wrong

The graph is the same in both files, apart from [remarks that become
notes](comments.md). Some things do not fit in every format.

**Turtle, N-Triples and RDF/XML have no named graphs.** If a TriG or N-Quads file has one,
graphfmt stops with an error and writes no file:

```text
orders.trig: error: the document has the graph <http://example.com/shop#week-52>, and Turtle has no named graphs
```

The message has the name from your file. A graph can also have none, such as `[] { … }` in TriG,
or an object with `@graph` and without `@id` in JSON-LD. Then the message says where it is, if
that is certain:

```text
orders.trig:12:4: error: the document has a named graph without a name of its own, and Turtle has no named graphs
```

**N-Quads and JSON-LD have no empty graphs.** If a TriG file has one, that is an error too.

**JSON-LD has no comments and no triple terms.** See [Make
JSON-LD](json-ld.md#what-json-ld-cannot-have).

**N-Triples and N-Quads have one statement on each line.** A comment on a property goes above
the first line with that property. A comment on a prefix goes to the end.

RDF/XML has more limits:

- **A property without a usable name.** RDF/XML writes a property as the name of an XML
  element. If its IRI ends in something like `/123`, that is not possible. graphfmt stops
  with an error, and writes no file.
- **A comment with `--` in it.** XML does not allow that, so the comment is left out, with
  a warning. Lines of dashes are the usual case:

```text
shop.ttl:8: warning: this comment is left out, because XML allows no `--` and no control characters in a comment
```

If the new file would take the place of the only file with such a comment, graphfmt stops with
an error instead, unless you pass `--remove-comments`.

Comments on prefixes go to the end of an RDF/XML file, because XML has no place for them.
A comment on the type of a subject goes above the subject, where a remark becomes a note.

RDF/XML can have processing instructions, such as `<?xml-stylesheet …?>`. The other
formats have nothing like them, so graphfmt refuses the file, unless you pass
`--remove-comments`.

## Which prefixes

The `.namespaces` file for the place of the *new* file counts. See
[Namespaces](namespaces.md#where-a-prefix-comes-from). That matters most for N-Triples and
N-Quads, which have no prefixes of their own.
