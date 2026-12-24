---
title: "Convert a file"
description: "Turn Turtle into RDF/XML, or RDF/XML into Turtle, with the comments."
permalink: /convert/
nav_order: 8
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

The new file is in [the canonical layout](canonical-layout.md), so formatting it again
changes nothing.

## Standard input and output

`--to` tells the syntax when no name does:

```sh
graphfmt --syntax rdf-xml --to turtle < in.rdf > out.ttl
graphfmt shop.rdf --to turtle --output -
```

## Keep two files in step

If you publish both files, check in CI that the second still belongs to the first:

```sh
graphfmt --check shop.ttl --output shop.rdf
```

This writes nothing. It prints `shop.rdf` and exits with code 1 if the file is missing or
out of date.

## What can go wrong

The graph is the same in both files, apart from [remarks that become
notes](comments.md). Some things do not fit in RDF/XML:

- **A property without a usable name.** RDF/XML writes a property as the name of an XML
  element. If its IRI ends in something like `/123`, that is not possible. graphfmt stops
  with an error, and writes no file.
- **A comment with `--` in it.** XML does not allow that, so the comment is left out, with
  a warning. Lines of dashes are the usual case:

```text
shop.ttl:8: warning: this comment is left out, because XML allows no `--` and no control characters in a comment
```

Comments on prefixes go to the end of an RDF/XML file, because XML has no place for them.
A comment on the type of a subject goes above the subject, where a remark becomes a note.

RDF/XML can have processing instructions, such as `<?xml-stylesheet …?>`. Turtle has
nothing like them, so graphfmt refuses the file, unless you pass `--remove-comments`.

## Which prefixes

The `.namespaces` file for the place of the *new* file counts. See
[Namespaces](namespaces.md#where-a-prefix-comes-from).
