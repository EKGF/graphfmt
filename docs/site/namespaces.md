---
title: "Namespaces"
description: "How prefixes affect the result of graphfmt, and how to solve errors about the default namespace."
permalink: /namespaces/
nav_order: 7
grapharch:
  subject: urn:graphfmt:website:page:namespaces
---

# Namespaces

A *namespace* is the common beginning of a group of IRIs, such as
`http://example.com/pets#`. A *prefix* is a short name for it, such as `pets`. With
the prefix, `http://example.com/pets#Dog` can be written as `pets:Dog`.

## graphfmt uses the prefixes in the file

The prefixes that a file declares appear in the result, in alphabetical order.
`--fibo` also adds `rdf`, `rdfs`, `owl` and `xs`, for the vocabularies that most
ontologies need.

So the prefixes are part of the document. If two people declare different prefixes
for the same namespace, their files differ, even when the statements are the same.
**Agree on the prefixes**, and set the same ones in each editor. Then the only
differences that you see are real changes.

## Give your own namespace a prefix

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

## Planned: one place for the prefixes

A `.namespaces` file is planned, to set the prefixes for all the ontologies in a
repository in one place. It does not exist yet, and its details are not decided.
