---
title: "Namespaces"
description: "Where the prefixes in a formatted file come from, and how to set them for a whole repository with a .namespaces file."
permalink: /namespaces/
nav_order: 7
grapharch:
  subject: urn:graphfmt:website:page:namespaces
---

# Namespaces

A *namespace* is the common beginning of a group of IRIs, such as
`http://example.com/pets#`. A *prefix* is a short name for it, such as `pets`. With
the prefix, `http://example.com/pets#Dog` can be written as `pets:Dog`.

## Where a prefix comes from

The [canonical layout](canonical-layout.md) declares only the prefixes that the file
uses, the shortest first. For each namespace, graphfmt takes the prefix from the first
of these that has one:

1. the file itself;
2. the nearest `.namespaces` file;
3. the well-known vocabularies that are built in, such as `rdfs`, `skos` and `schema`;
4. the namespace itself. graphfmt makes a readable prefix from it, and tells you:

```text
order.ttl: warning: no prefix is declared for <http://other.example/stock#>; it gets 'stock:'
```

graphfmt makes a prefix only for a namespace of terms: subjects, properties, datatypes
and classes. A link to a web page stays a whole IRI.

The prefix in the file wins, because a file can come from somebody else. Its prefixes
are part of how its authors write it.

## Set the prefixes for a repository

Put a file called `.namespaces` in the root of your repository, with one prefix and its
namespace on each line:

```text
# our own
shop http://example.com/shop#

# published by others: do not touch
!vendor/
```

graphfmt looks for this file in the folder of the document, and then in each folder
above it, up to the root of the repository (the folder with `.git`). If several files
have a prefix for a namespace, the nearest one wins.

### Leave files alone

A line that starts with `!` is a pattern, as in `.gitignore`, relative to the folder of
the `.namespaces` file. graphfmt does not change or check a file that matches it, and
says so:

```text
vendor/stock.ttl: note: excluded by /home/ada/shop/.namespaces
```

This works with `--fibo` too.

## Namespaces that are almost the same

`http://schema.org/` and `https://schema.org/` look the same, but they are different
namespaces, so `name` in one is not `name` in the other. That is often a mistake.
graphfmt warns about it and changes nothing:

```text
people.ttl: warning: <https://schema.org/> is almost <http://schema.org/>, known as 'schema:' (the built-in table); they differ in: http or https
```

With `--check`, this gives [exit code](exit-codes.md) 1.

## Prefixes with `--fibo`

[The FIBO layout](fibo-layout.md) declares all prefixes of the file, in alphabetical
order, and adds `rdf`, `rdfs`, `owl` and `xs`. It takes no prefixes from a `.namespaces`
file.

So the prefixes are part of the document. If two people declare different prefixes for
the same namespace, their files differ, even when the statements are the same. Agree on
the prefixes, and set the same ones in each editor.

### Give your own namespace a prefix

Many editors declare the namespace of your ontology as the *default namespace*, the
one without a prefix:

```xml
<rdf:RDF xmlns="http://example.com/pets#">
```

The FIBO layout does not use it. IRIs of classes are then written in full, which
makes long lines. A property in that namespace cannot be written at all, because this
layout always writes a property with its prefix, and graphfmt stops:

```text
ontology.rdf: error: cannot write the property <http://example.com/pets#hasOwner>: only the default namespace covers the IRI, and it is not written
```

Declare the namespace with a prefix too, in your editor or in the first lines of the
file:

```xml
<rdf:RDF xmlns="http://example.com/pets#" xmlns:pets="http://example.com/pets#">
```

In Protégé, add the prefix on the *Ontology prefixes* tab.
