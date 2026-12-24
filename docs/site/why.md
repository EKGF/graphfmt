---
title: "Why format ontologies"
description: "What noisy diffs cost the people who edit and review ontologies, shown with one changed label."
permalink: /why/
nav_order: 3
grapharch:
  subject: urn:graphfmt:website:page:why
---

# Why format ontologies

An ontology is a set of statements. A set has no order, so every editor is free
to save the statements in an order of its own, with its own indentation and its
own way of writing things. The files look different, but they mean the same.

That freedom is a problem as soon as people work together.

## What noisy diffs cost

A *diff* is the list of lines that changed between two versions of a file. It is
what a reviewer reads in a pull request. If an editor rewrites the whole file,
the diff shows the whole file, and then:

- **Reviewers cannot see the change.** One new definition hides among thousands
  of lines that only moved. Mistakes get approved because nobody can find them.
- **Changes collide.** Two people who changed different classes get a merge
  conflict, because both of them changed every line.
- **History stops helping.** Git names the last person who saved the file as the
  author of nearly every line, not the person who wrote the definition.
- **Teams have to agree on one editor**, because a second one would rewrite
  everything.

## An example

Here is a small ontology with an animal, a cat and a dog:

```xml
<?xml version="1.0"?>
<rdf:RDF xmlns:pets="http://example.com/pets#"
     xmlns:owl="http://www.w3.org/2002/07/owl#"
     xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"
     xmlns:rdfs="http://www.w3.org/2000/01/rdf-schema#">
    <owl:Ontology rdf:about="http://example.com/pets"/>
    <owl:Class rdf:about="http://example.com/pets#Animal">
        <rdfs:label>animal</rdfs:label>
    </owl:Class>
    <owl:Class rdf:about="http://example.com/pets#Cat">
        <rdfs:subClassOf rdf:resource="http://example.com/pets#Animal"/>
        <rdfs:label>cat</rdfs:label>
    </owl:Class>
    <owl:Class rdf:about="http://example.com/pets#Dog">
        <rdfs:subClassOf rdf:resource="http://example.com/pets#Animal"/>
        <rdfs:label>dog</rdfs:label>
    </owl:Class>
</rdf:RDF>
```

Someone opens it in another tool, changes the label `dog` to `domestic dog`, and
saves it:

```xml
<?xml version="1.0" encoding="utf-8"?>
<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"
  xmlns:owl="http://www.w3.org/2002/07/owl#"
  xmlns:pets="http://example.com/pets#"
  xmlns:rdfs="http://www.w3.org/2000/01/rdf-schema#">
  <rdf:Description rdf:about="http://example.com/pets#Dog">
    <rdfs:label>domestic dog</rdfs:label>
    <rdf:type rdf:resource="http://www.w3.org/2002/07/owl#Class"/>
    <rdfs:subClassOf rdf:resource="http://example.com/pets#Animal"/>
  </rdf:Description>
  <rdf:Description rdf:about="http://example.com/pets#Animal">
    <rdfs:label>animal</rdfs:label>
    <rdf:type rdf:resource="http://www.w3.org/2002/07/owl#Class"/>
  </rdf:Description>
  <rdf:Description rdf:about="http://example.com/pets">
    <rdf:type rdf:resource="http://www.w3.org/2002/07/owl#Ontology"/>
  </rdf:Description>
  <rdf:Description rdf:about="http://example.com/pets#Cat">
    <rdfs:label>cat</rdfs:label>
    <rdf:type rdf:resource="http://www.w3.org/2002/07/owl#Class"/>
    <rdfs:subClassOf rdf:resource="http://example.com/pets#Animal"/>
  </rdf:Description>
</rdf:RDF>
```

One word was added. Yet all the lines but the last are different: `diff` reports
39 changed lines. Can you see at a glance that nothing else changed?

Now format both versions with `graphfmt --fibo`, and compare the results:

```diff
 	<owl:Class rdf:about="&pets;Dog">
 		<rdfs:subClassOf rdf:resource="&pets;Animal"/>
-		<rdfs:label>dog</rdfs:label>
+		<rdfs:label>domestic dog</rdfs:label>
 	</owl:Class>
```

That is the whole diff: the change, and nothing else.

## It works best when nobody has to remember it

Keep using the editor you like. Let a hook format the files when you commit, and
let CI check them in each pull request. [CI and pre-commit](automation.md) shows
how to set up both.

The first time you format a file, its diff is large, because everything moves to
its fixed place. Do that once, in a commit of its own, with no other changes.

## With thanks to rdf-toolkit

The idea is not new. The EDM Council's
[rdf-toolkit](https://github.com/edmcouncil/rdf-toolkit) has kept FIBO in one
stable layout for years, and showed how well this works for a large ontology with
many authors. The layout that graphfmt writes is the work of the authors of
rdf-toolkit, and graphfmt follows it with gratitude.
