---
title: "Why format graph files"
description: "What noisy diffs cost the people who edit and review graph files, shown with one changed value."
permalink: /why/
nav_order: 3
grapharch:
  subject: urn:graphfmt:website:page:why
---

# Why format graph files

An RDF graph is a set of statements, whether it holds product data, a vocabulary or
an ontology. A set has no order, so every tool is free to save the statements in an
order of its own, with its own indentation and its own way of writing things. The
files look different, but they mean the same.

That freedom is a problem as soon as people work together.

## What noisy diffs cost

A *diff* is the list of lines that changed between two versions of a file. It is
what a reviewer reads in a pull request. If a tool rewrites the whole file,
the diff shows the whole file, and then:

- **Reviewers cannot see the change.** One new statement hides among thousands
  of lines that only moved. Mistakes get approved because nobody can find them.
- **Changes collide.** Two people who changed different things get a merge
  conflict, because both of them changed every line.
- **History stops helping.** Git names the last person who saved the file as the
  author of nearly every line, not the person who wrote the statement.
- **Teams have to agree on one tool**, because a second one would rewrite
  everything.

## Files that change for no reason

It gets worse: a file can change when nobody changed anything. Two people use
different tools, or different versions of the same tool, such as Protégé. One of
them opens a file and saves it. The graph is the same, but the file is not.

Git only sees that the file is different. So it ends up in a pull request, and
someone has to review it, only to find that there was nothing to review. The next
person saves it with the other version, and it all changes back.

With graphfmt, the same graph is the same file. If nothing changed, there is no diff,
and the file is not in the pull request at all. ([Notation3](notation3.md) files
keep the order that they were written in, and [JSON-LD](json-ld.md) files their shape.)

## An example

Here is a small file with an order, a customer and two products:

```turtle
@prefix schema: <http://schema.org/> .
@prefix shop: <https://shop.example/id/> .

shop:order-1001
    a schema:Order ;
    schema:customer shop:alice ;
    schema:orderedItem shop:lamp , shop:desk .

shop:alice
    a schema:Person ;
    schema:name "Alice" ;
    schema:address [
        a schema:PostalAddress ;
        schema:addressLocality "Utrecht" ;
        schema:addressCountry "NL"
    ] .

shop:lamp a schema:Product ; schema:name "Desk lamp" ; schema:color "black" .
shop:desk a schema:Product ; schema:name "Standing desk" ; schema:color "oak" .
```

Someone opens it in another tool, changes the color of the lamp from black to white,
and saves it:

```turtle
@prefix schema: <http://schema.org/> .
@prefix shop: <https://shop.example/id/> .

shop:desk schema:color "oak" ;
  schema:name "Standing desk" ;
  a schema:Product .

shop:lamp schema:color "white" ;
  schema:name "Desk lamp" ;
  a schema:Product .

_:b0 schema:addressCountry "NL" ;
  schema:addressLocality "Utrecht" ;
  a schema:PostalAddress .

shop:alice schema:address _:b0 ;
  schema:name "Alice" ;
  a schema:Person .

shop:order-1001 schema:customer shop:alice ;
  schema:orderedItem shop:desk, shop:lamp ;
  a schema:Order .
```

One value was changed. Yet `diff` reports 31 changed lines. Can you see at a glance
that nothing else changed?

Now format both versions with `graphfmt`, and compare the results:

```diff
 
 shop:lamp a schema:Product ;
-    schema:color "black" ;
+    schema:color "white" ;
     schema:name "Desk lamp" ;
 .
```

That is the whole diff: the change, and nothing else.

And if they had only opened the file and saved it, without changing the color? Then
`diff` would still report 31 changed lines. After `graphfmt`, the two files are
identical.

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
many authors. The layout that `graphfmt --fibo` writes is the work of the authors
of rdf-toolkit, and graphfmt follows it with gratitude.
