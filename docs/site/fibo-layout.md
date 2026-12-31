---
title: "The FIBO layout"
description: "The RDF/XML layout that graphfmt --fibo writes: where it comes from, how closely it matches FIBO, and what it refuses."
permalink: /fibo-layout/
nav_order: 5
grapharch:
  subject: urn:graphfmt:website:page:fibo-layout
---

# The FIBO layout

```sh
graphfmt --fibo ontology.rdf
```

[FIBO](https://spec.edmcouncil.org/fibo/), the Financial Industry Business Ontology, is
a large, open dictionary of financial terms, such as loan, share and bank, that both
people and computers can read.

`--fibo` writes RDF/XML in the layout of [FIBO's own files](https://github.com/edmcouncil/fibo).
You can use it for any RDF/XML file; nothing in it is about finance.

## Where it comes from

FIBO formats its files with the EDM Council's
[rdf-toolkit](https://github.com/edmcouncil/rdf-toolkit) each time someone commits.
`--fibo` writes what rdf-toolkit 2.0 writes with the options of that commit hook:
`--use-dtd-subset --inline-blank-nodes --infer-base-iri --omit-xmlns-namespace`.
The rules are the work of the authors of rdf-toolkit, and graphfmt follows them
with thanks.

## What it looks like

```xml
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE rdf:RDF [
	<!ENTITY loans "http://example.com/loans#">
	<!ENTITY owl "http://www.w3.org/2002/07/owl#">
	<!ENTITY rdf "http://www.w3.org/1999/02/22-rdf-syntax-ns#">
	<!ENTITY rdfs "http://www.w3.org/2000/01/rdf-schema#">
	<!ENTITY xs "http://www.w3.org/2001/XMLSchema#">
]>
<rdf:RDF xml:base="http://example.com/loans"
	xmlns:loans="http://example.com/loans#"
	xmlns:owl="http://www.w3.org/2002/07/owl#"
	xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"
	xmlns:rdfs="http://www.w3.org/2000/01/rdf-schema#"
	xmlns:xs="http://www.w3.org/2001/XMLSchema#">
	
	<owl:Ontology rdf:about="http://example.com/loans">
	</owl:Ontology>
	
	<owl:Class rdf:about="&loans;Loan">
		<rdfs:label>loan</rdfs:label>
	</owl:Class>
	
	<owl:Class rdf:about="&loans;Mortgage">
		<rdfs:subClassOf rdf:resource="&loans;Loan"/>
		<rdfs:subClassOf>
			<owl:Restriction>
				<owl:onProperty rdf:resource="&loans;isSecuredBy"/>
				<owl:someValuesFrom rdf:resource="&loans;Property"/>
			</owl:Restriction>
		</rdfs:subClassOf>
		<rdfs:label>mortgage</rdfs:label>
	</owl:Class>

</rdf:RDF>
```

- The prefixes come first, in alphabetical order, each one also as an *entity*, a
  short name such as `&loans;` that keeps long IRIs readable.
- The base IRI is that of the ontology in the file.
- The ontology itself comes before its classes and properties.
- Restrictions and other blank nodes are nested in the place that uses them.
- Lines are indented with tabs.

The [documentation of rdf-canonical-form](https://legra-ai.github.io/rdf-canonical-form/order/),
the library that sorts the statements, has every rule of the order.

## How closely it matches

FIBO has 296 RDF/XML files, and its commit hook formats 291 of them. graphfmt gives
**290 of those 291 back byte for byte**, also after their statements were put in a
random order. For the other five it writes what rdf-toolkit writes. A test checks
this against a fixed version of FIBO whenever the code changes.

The one file that differs is `SecuritiesIdentificationIndividuals.rdf`. It has two
restrictions that rdf-toolkit cannot tell apart, so it keeps the order that it
finds. graphfmt always writes them in the same order, and rdf-toolkit leaves that
result as it is.

## Three changes to literals

A *literal* is a value, such as the text of a label. As rdf-toolkit does, `--fibo`
changes literals in three cases:

- it removes white space at the beginning and the end;
- it turns carriage returns into line feeds;
- it puts the region of a language tag in upper case: `en-us` becomes `en-US`.

graphfmt reports each literal that it changes on standard error:

```text
ontology.rdf: note: <http://example.com/loans#Loan> <http://www.w3.org/2000/01/rdf-schema#label>: put the region of its language in upper case: "loan"@en-gb -> "loan"@en-GB
```

These are the only changes to what a file says.

## Comments

This layout has no comments and no XML processing instructions, because rdf-toolkit
leaves them out. graphfmt says so, and where the first one is:

```text
ontology.rdf:2: warning: the --fibo layout leaves out 3 comments
```

[The canonical layout](canonical-layout.md#comments) keeps comments.

## What is refused

Some graphs cannot be written in this layout without losing or changing a
statement. graphfmt then stops with [exit code](exit-codes.md) 4, names the
statement, and leaves the file as it was.

The most common case is a blank node that two statements refer to. The layout nests
a blank node in the one place that uses it, so the second place would lose it:

```text
ontology.rdf: error: blank node _:house cannot be written inline: 2 statements refer to it: <http://example.com/loans#LoanA> <http://example.com/loans#isSecuredBy>; <http://example.com/loans#LoanB> <http://example.com/loans#isSecuredBy>
```

Give the node an IRI, or repeat its content in each place.

Parts of RDF 1.2 in a file that does not say `rdf:version="1.2"` are refused too, as in
[the canonical layout](canonical-layout.md#what-rdfxml-has-no-meaning-for).

The other cases are about prefixes: see [Namespaces](namespaces.md).
