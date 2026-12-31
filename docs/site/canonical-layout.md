---
title: "The canonical layout"
description: "The layout that graphfmt writes for Turtle, TriG, N-Triples, N-Quads and RDF/XML files: one order, one rule for long lines, and what happens to blank nodes and comments."
permalink: /canonical-layout/
nav_order: 6
grapharch:
  subject: urn:graphfmt:website:page:canonical-layout
---

# The canonical layout

`graphfmt shop.ttl` writes this:

```turtle
PREFIX ex: <http://example.com/shop#>
PREFIX xsd: <http://www.w3.org/2001/XMLSchema#>
PREFIX schema: <http://schema.org/>

ex:ada a schema:Person ;
    schema:name "Ada" ;
.

ex:order-7 a schema:Order ;
    schema:customer ex:ada ;
    schema:orderDate "2026-05-01"^^xsd:date ;
    schema:orderedItem
        [ a schema:OrderItem ;
            schema:orderQuantity 2 ;
            schema:orderedItem ex:teapot
        ] ,
        [ a schema:OrderItem ;
            schema:orderQuantity 6 ;
            schema:orderedItem ex:cup
        ] ;
.
```

Every property ends with `;`, and the full stop has a line of its own. So when you
add a property at the end, no other line changes.

*Canonical* means that there is one right way to write each graph. The order in the
file and the labels of blank nodes make no difference.

## The rules

- **One order.** Ontologies come first, then the other subjects with an IRI, then
  blank nodes. In a subject, `rdf:type`, `rdfs:subClassOf`, `rdfs:label` and a few
  other properties come first. The rest is in the order of Unicode code points.
- **One rule for several values.** They stay on one line if that line has at most 120
  characters. Otherwise each value gets a line of its own. The same goes for types,
  and for the members of a list. An empty list is `()`.
- **Blank nodes** are written where they are used. A blank node that is used twice, or
  that leads back to itself, needs a label. graphfmt makes it from the content of the
  node, such as `_:cac3f9a4563f626cd`. A change elsewhere in the file does not change it.
- **Prefixes** are declared only if the file uses them. [Namespaces](namespaces.md)
  says where they come from.
- **Values** never change. Strings always have double quotes, or `"""` if they have a
  line break. Characters that nobody sees are [written as codes](#invisible-characters).
- `VERSION "1.2"` appears only if the file uses something that is new in RDF 1.2.

The [full description](https://legra-ai.github.io/rdf-turtle-codec/docs/deterministic-serialization/#form-1-turtle-layout)
has every detail.

## TriG

TriG is Turtle with named graphs. `graphfmt orders.trig` writes this:

```trig
PREFIX ex: <http://example.com/shop#>
PREFIX prov: <http://www.w3.org/ns/prov#>

ex:week-52
    prov:generatedAtTime "2026-12-26" ;
.

GRAPH ex:week-52 {
    ex:order-1 a ex:Order ;
        ex:total 25 ;
    .

    ex:order-2 a ex:Order ;
        ex:total 40 ;
    .
}
```

- **The default graph comes first**, without braces. So a file without named graphs looks
  the same in TriG and in Turtle.
- **Each named graph has one block.** The graphs are in the order of their names, and those
  with a blank node as name come last. An empty graph stays, as `GRAPH ex:empty {` and `}`.
- **A blank node that is used in two graphs** has one label in both.
- **A comment above a graph** stays above it, and does not become a note. A remark above a
  subject becomes a note in the graph of that subject.

## N-Triples and N-Quads

These have one statement on each line. `graphfmt orders.nq` writes this:

```text
<http://example.com/order-1> <http://example.com/buyer> _:c379f317e34c82a0c <http://example.com/week-52> .
# No buyer yet.
<http://example.com/order-2> <http://example.com/total> "40" <http://example.com/week-52> .
_:c379f317e34c82a0c <http://example.com/name> "Pat" . # a regular
```

- **Every line has the canonical form** that the W3C defines for
  [N-Triples](https://www.w3.org/TR/rdf12-n-triples/#canonical-ntriples) and
  [N-Quads](https://www.w3.org/TR/rdf12-n-quads/#canonical-quads) in RDF 1.2: one space
  between the parts, one way to write each character, and languages in lower case. There is
  no `VERSION` line.
- **The lines are in the order of their code points**, and each is there once.
- **Every blank node has a label**, made from what the node says. The W3C's definition
  leaves the labels open. The ones of RDF Dataset Canonicalization, `c14n0`, `c14n1` and so
  on, would give a large diff for a small change, so graphfmt does not use them.
- **All comments stay comments.** One above a line goes along with that line, and so does one
  at its end. Those at the top stay there if an empty line follows them. The W3C's canonical
  form has no comments: `--remove-comments` gives exactly that form.

## RDF/XML

`graphfmt shop.rdf` writes this:

```xml
<?xml version="1.0" encoding="UTF-8"?>
<rdf:RDF
    xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"
    xmlns:schema="http://schema.org/">

    <schema:Product rdf:about="https://shop.example/id/desk">
        <schema:name>Standing desk</schema:name>
    </schema:Product>

    <schema:Product rdf:about="https://shop.example/id/lamp">
        <schema:color>black</schema:color>
        <schema:offers>
            <rdf:Description>
                <schema:price rdf:datatype="http://www.w3.org/2001/XMLSchema#integer">40</schema:price>
            </rdf:Description>
        </schema:offers>
    </schema:Product>

</rdf:RDF>
```

The order, the blank nodes, the prefixes and the values follow the rules above. RDF/XML
has a few more:

- An individual is an `owl:NamedIndividual` element, whatever its other types are. The
  element of any other subject is its first type.
- There are no entities, and every IRI is written in full.
- A property needs a name that XML allows. If its IRI has none, graphfmt stops with an
  error. It does the same for the few control characters that XML does not have.
- An XML literal is written as text, with its datatype.

For the layout that FIBO uses, see [`--fibo`](fibo-layout.md).

## Invisible characters

A label can have a character that nobody sees, often from copied text. Here a zero-width
space is between the two words. In Turtle and TriG, graphfmt writes:

```turtle
ex:desk schema:name "Standing\u200Bdesk" ;
.
```

And in RDF/XML:

```xml
<schema:name>Standing&#x200B;desk</schema:name>
```

The value stays the same, but now you see it in a review, and can remove it. This goes for
strings and for IRIs. These characters are written as codes:

| Characters | What they are |
| --- | --- |
| U+0000 to U+001F, U+007F to U+009F | Control characters |
| U+200B, U+2060, U+FEFF | Zero-width space, word joiner, byte order mark |
| U+2028, U+2029 | Line and paragraph separator |
| U+202A to U+202E, U+2066 to U+2069 | They change the direction of the text around them, so a line can look like another one |
| U+FFF9 to U+FFFB | Marks around annotations between lines |

- **Tab, line feed and carriage return** have their usual forms. In Turtle they are `\t`, a
  real line break and `\r`. In RDF/XML, tabs and line breaks stay as they are, and a carriage
  return is `&#xD;`.
- **Characters that text needs stay as they are**, although nobody sees them: the soft
  hyphen, the joiners in Persian, in languages of India and in emoji, and the direction marks
  next to Arabic or Hebrew.
- **Comments** have no codes, so their text stays as it is. If a comment has a character
  that changes the direction of the text, graphfmt warns, because the comment can look
  different from what it says:

  ```text
  shop.ttl:8: warning: this comment has a character that changes the direction of the text (U+202E), so it can look different from what it says
  ```

- **N-Triples and N-Quads** follow the canonical form of the W3C, which has a list of its own.
- **Notation3** has codes in strings and in IRIs too. Tabs, line breaks and the codes that
  are there already stay as you wrote them. A name such as `ex:desk` cannot have codes, so its
  characters stay.
- **JSON-LD** has codes such as `\u200B`, [in names and in the context too](json-ld.md#characters-that-nobody-sees).

## Comments

A remark above a subject [becomes a note in the graph](comments.md), and the comments that the OWL API
[generated](comments.md#what-the-owl-api-generated-is-left-out) are left out. Every other
comment stays with what it belongs to, also when that moves:

```turtle
##### Our best sellers #####
ex:teapot a schema:Product ;
    schema:color "blue" ; # was green until 2025
    # in euros
    schema:price 40 ;
.
```

- **On lines of its own**, a comment belongs to what follows it: a subject, a property,
  a value or a prefix.
- **At the end of a line**, it belongs to what that line says.
- **At the top**, before the first prefix, it belongs to the file. Without prefixes, that
  is what comes before the first empty line.
- **With nothing after it**, it stays at the end of its subject, blank node, list or file.

The text never changes, apart from its indentation. If a prefix is not used, its line
goes, but its comment moves to the top of the file.

A heading such as `##### Products #####` belongs to the subject below it. Subjects are
sorted, so the heading goes where that subject goes.

`--keep-comments` keeps all of them as comments, and `--remove-comments` leaves all
comments out. XML comments follow the same rules. Processing
instructions, such as `<?xml-stylesheet …?>`, have no place in this layout, so graphfmt
refuses a file that has them:

```text
shop.rdf:2:1: error: the document has 1 processing instruction, which would be lost; --remove-comments formats it without them, and without comments
```

## What RDF/XML has no meaning for

By the W3C's rules for RDF/XML, some parts of a file say nothing about the graph. Other tools drop them
without a word. graphfmt does not.

**Triple terms and base directions** belong to RDF 1.2, and count only in a file that says so. Without
that, a property with `rdf:parseType="Triple"` is gone with all that is in it. So graphfmt stops with
[exit code](exit-codes.md) 4, and leaves the file as it was:

```text
shop.rdf:4:5: error: a triple term (`rdf:parseType="Triple"`) has no meaning without rdf:version="1.2", so it would be lost; add rdf:version="1.2" to rdf:RDF
```

**Attributes without a place in the graph** are left out with a warning: `xml:lang` on a value with a
datatype, `its:dir` on a text without a language, and others that start with `xml`, such as `xml:id`.

```text
shop.rdf:5: warning: 3 attributes are left out, because the graph has no place for them; the first is `xml:lang="en"` on a value with a datatype
```

Both are the same with `--fibo`, and when you [convert](convert.md) a file.

## Not the same as RDFC-1.0

The W3C has a standard called
[RDF Dataset Canonicalization](https://www.w3.org/TR/rdf-canon/), or RDFC-1.0. It
makes a sorted list of statements for computers, to sign or compare. graphfmt writes
documents for people, to read, edit and review. The two do not replace each other.
