# rdf-canonical-form

Puts the statements of an RDF graph in one order that depends on the graph
alone: not on the order of the source, and not on its blank node labels.

A writer that follows this order gives the same document for the same graph,
so a change to the graph is a small change to the document.

- `OrderingStage` takes statements in any order.
- `OrderedGraph` returns them as a stream of `SubjectTree`s: a top-level
  subject with its properties, their values, and the blank nodes nested in
  them, all in document order.

## The order

There is one order for now, that of the
[EDM Council's rdf-toolkit](https://github.com/edmcouncil/rdf-toolkit) 2.0,
which has kept the Financial Industry Business Ontology (FIBO) in one layout
for years. This crate reimplements its comparators, with thanks to its
authors; see `NOTICE.md` in the repository for the licence.

- Text compares by UTF-16 code unit.
- Ontologies come first, then the other IRIs, then the blank nodes that
  nothing refers to.
- Eight predicates come first: `rdf:type`, `rdfs:subClassOf`,
  `rdfs:subPropertyOf`, `owl:sameAs`, `rdfs:label`, `rdfs:comment`,
  `owl:onProperty` and `owl:onClass`. The others follow by IRI.
- IRIs and literals are ordered together by text, and blank nodes come last,
  ordered by their content.

Where rdf-toolkit decides by the labels of its parser, because two nested
blank nodes have the same content, this crate goes on with the rest of the
content.

## What it refuses

A blank node is written in the one place where it is used. If several
statements refer to it, or if it contains itself, the result is a typed error
that names the node and those statements.

## Memory

The statements are sorted by [sort-governor](https://crates.io/crates/sort-governor),
which spills to disk when they do not fit in its budget. In memory, outside
that budget, are one top-level subject at a time and the IRIs of the
ontologies. `OrderingLimits` bounds both, and also the length of the sort keys
and the nesting depth. Reaching a bound is a typed error.

## Not RDFC-1.0

[RDF Dataset Canonicalization](https://www.w3.org/TR/rdf-canon/) gives blank
nodes labels that identify them, for hashing and signing. This crate orders
the statements of a document for people to read, and gives no labels.
