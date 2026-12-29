---
title: "Notation3"
description: "How graphfmt formats Notation3 files with rules: one layout, in the order that you wrote, with all your comments."
permalink: /notation3/
nav_order: 8
grapharch:
  subject: urn:graphfmt:website:page:notation3
---

# Notation3

You wrote these rules in `shop.n3`:

```n3
@prefix math: <http://www.w3.org/2000/10/swap/math#>.
@prefix : <http://example.com/shop#>.

:teapot a :Product; :price 40 .
:cup a :Product; :price 6 .


# Cheap products are bargains.
{?p a :Product. ?p :price ?price. ?price math:lessThan 10} => {?p a :Bargain}.
{?p a :Bargain} => {?p :isPopular true}.
```

`graphfmt shop.n3` makes this of it:

```n3
@prefix : <http://example.com/shop#> .
@prefix math: <http://www.w3.org/2000/10/swap/math#> .

:teapot a :Product ;
    :price 40 ;
.
:cup a :Product ;
    :price 6 ;
.

# Cheap products are bargains.
{
    ?p a :Product .
    ?p :price ?price .
    ?price math:lessThan 10 .
} => {
    ?p a :Bargain .
} .
{ ?p a :Bargain } => { ?p :isPopular true } .
```

[Notation3](https://w3c-cg.github.io/N3/spec/), or N3, is Turtle with rules: if what is in
the first braces holds, then so does what is in the second.

## What stays, and what changes

graphfmt keeps the **order that you wrote**, because the order of rules is part of how
people read them. For [the other formats](canonical-layout.md), it chooses the order.

These stay too:

- every comment, between the same two words. No comment becomes [a note](comments.md);
- how you grouped statements with `;` and `,`;
- relative IRIs, such as `<lamp>`. So [`--base`](usage.md#relative-iris) has no use here, and
  graphfmt refuses it;
- how you wrote values, and words such as `=>`, `a` and `is … of`. Only
  [characters that nobody sees](canonical-layout.md#invisible-characters) become codes, such as
  `\u200B`;
- prefixes that no statement uses, because the author declared them.

Only this changes: spaces, line breaks, empty lines, the dots and semicolons that mean
nothing, the place and the notation of prefixes, and those codes.

## The rules

- **A line has at most 120 characters**, if the names in it allow that. What does not fit is
  broken into lines that are indented by four spaces. A property and its value stay together,
  also if both have very long names.
- **Several statements in braces** get a line each, also if they would fit on one. If one
  side of a rule is broken into lines, so is the other.
- **Several properties** with `;` get a line each. The full stop then has a line of its own,
  so that a new property at the end changes no other line.
- **One empty line** stays where you had one or more.
- **Prefixes** go to the top, sorted, as `@prefix`. RDFLib 7.6, for one, does not read
  `PREFIX` in N3 files.
- **Prefixes stay where they are** if a file declares one twice, or uses one before its
  declaration, or if the move would change an address in another way.

### Triples about triples

N3 files can use the new terms of RDF 1.2. These two statements say since when `:teapot` is
on sale, and who says so:

```n3
VERSION "1.2"
PREFIX : <http://example.com/shop#>
:teapot :status :OnSale ~:sale {|:since 2026; :source :catalogue|}.
<<:teapot :status :OnSale ~:sale>> :approvedBy :manager.
```

graphfmt makes this of them:

```n3
@version "1.2" .
@prefix : <http://example.com/shop#> .

:teapot :status :OnSale ~ :sale {|
    :since 2026 ;
    :source :catalogue
|} .
<< :teapot :status :OnSale ~ :sale >> :approvedBy :manager .
```

- **A triple in brackets**, `<<( … )>>` or `<< … >>`, always stays on one line, unless there
  is a comment in it.
- **An annotation**, `{| … |}`, follows the rules of `[ … ]`: several properties get a line
  each.
- **A version** goes to the top, before the prefixes, as `@version`. It is about what comes
  after it. So it stays where it is if a statement or another version comes before it, or if
  the prefixes stay.

[Your prefixes](namespaces.md) work as for Turtle: the one in the file wins, unless you
pass `--override-prefixes`.

## Nothing is lost

Before graphfmt writes a file, it reads the new text again and compares it with yours, word
by word. If there is any difference in meaning, it stops, and the file stays as it was.

We format every valid document of the [W3C tests for N3](https://github.com/w3c/N3) this way.

## What does not work

- **Converting.** The other formats cannot say what a rule says, so `--output` and `--to`
  only work from N3 to N3.
- **`graphfmt namespaces`** does not read `.n3` files.
- **Lists, formulas and paths in a triple in brackets**, such as `<< :a :b ( 1 2 ) >>`, are
  errors, because RDF 1.2 does not have them. The file stays as it was.
