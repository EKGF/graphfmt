---
title: "Namespaces"
description: "Where the prefixes in a formatted file come from, and how to give a whole repository the same ones with a .namespaces file."
permalink: /namespaces/
nav_order: 10
grapharch:
  subject: urn:graphfmt:website:page:namespaces
---

# Namespaces

Give a whole repository the same prefixes, in one file called `.namespaces`:

```text
pets http://example.com/pets#
shop http://example.com/shop#
```

A *namespace* is the common beginning of a group of IRIs, and a *prefix* is a short
name for it. With this file, `http://example.com/pets#Dog` can be written as `pets:Dog`.

## Create the file

In the root of your repository, run:

```sh
graphfmt namespaces
```

graphfmt reads the `.ttl`, `.trig`, `.nt`, `.nq`, `.rdf`, `.owl`, `.ofn`, `.owx`, `.omn`, `.owj` and `.owjl` files in this folder and
the folders in it, and tells you what it adds:

```text
.namespaces: note: add 'pets:' for <http://example.com/pets#>
.namespaces: note: add 'stock:' for <http://other.example/stock#>, for which no file declares a prefix
```

Run it again when your files use something new. It only adds lines: your own lines and
comments stay as they are. If no file declares a prefix for a namespace, graphfmt makes
one. You can change it.

| Option | Meaning |
| --- | --- |
| `--prune` | Also remove the lines for namespaces that no file uses |
| `--check` | Write nothing; exit with [code](exit-codes.md) 1 if the file would change |

For another folder, name it: `graphfmt namespaces data`.

graphfmt passes over hidden files, links, and what your `.gitignore` files exclude. It
does not read `.xml` files and web pages either, because many of those have no graph.
The well-known prefixes that are built in, such as `rdfs` and `skos`, need no line. If a
file cannot be read, nothing is written.

### When your files do not agree

```text
.namespaces: warning: <http://example.com/shop#> has several prefixes: 'shop:' in a.ttl, 'store:' in b.ttl
.namespaces: warning: 'ex:' stands for several namespaces: <http://one.example/#> in c.ttl, <http://two.example/#> in d.ttl
```

graphfmt adds nothing for these namespaces. Choose a prefix, and add the line yourself.

## Where a prefix comes from

The [canonical layout](canonical-layout.md) declares only the prefixes that the file
uses, the shortest first. For each namespace, graphfmt takes the prefix from the first
of these that has one:

1. the file itself;
2. the nearest `.namespaces` file: in the folder of the file, or in one above it, up to
   the root of the repository (the folder with `.git`);
3. the well-known vocabularies that are built in, such as `rdfs`, `skos` and `schema`;
4. the namespace itself. graphfmt makes a readable prefix from it, and tells you:

```text
order.ttl: warning: no prefix is declared for <http://other.example/stock#>; it gets 'stock:'
```

graphfmt makes a prefix only for a namespace of terms: subjects, properties, datatypes
and classes. A link to a web page stays a whole IRI. So does the IRI of an ontology, and
of what it imports, unless the first three sources have a prefix for it:

```turtle
<http://example.com/ontologies/shop> a owl:Ontology ;
    owl:imports <http://example.com/ontologies/core> ;
.
```

### Use the same prefixes everywhere

The prefix in the file wins, because a file can come from somebody else: its prefixes
are part of how its authors write it. If all files are yours, let `.namespaces` win:

```sh
graphfmt --override-prefixes *.ttl
```

```text
order.ttl: note: 's:' becomes 'shop:' for <http://example.com/shop#>
```

If a file uses one of your prefixes for something else, that namespace gets another
prefix, and graphfmt warns you. This option does not work with `--fibo`, which keeps
the prefixes of the file. It does work for [Notation3](notation3.md) and
for [OWL functional syntax](owl-functional.md#prefixes), [OWL/XML](owl-xml.md),
[OWL Manchester syntax](owl-manchester.md) and [OWL/JSON](owl-json.md).

## Leave files alone

```text
# published by others: do not touch
!vendor/
```

A line that starts with `!` is a pattern, as in `.gitignore`, relative to the folder of
the `.namespaces` file. graphfmt does not change, check or survey a file that matches
it. When you name such a file, it says so:

```text
vendor/stock.ttl: note: excluded by /home/ada/shop/.namespaces
```

This works with `--fibo` too.

## Copies of JSON-LD contexts

```text
@context https://example.com/shop/v1 contexts/shop-v1.jsonld
```

A line that starts with `@context` names a JSON-LD context by its address, and then the file
with your copy of it, relative to the folder of the `.namespaces` file. graphfmt never fetches a
context, so this is how it can know what one says. See
[JSON-LD](json-ld.md#contexts-with-an-address). `graphfmt namespaces` keeps these lines, also
with `--prune`.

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
