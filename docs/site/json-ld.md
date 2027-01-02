---
title: "JSON-LD"
description: "How graphfmt formats JSON-LD files, with your context, names and values, and converts them to Turtle, TriG, N-Triples, N-Quads and RDF/XML and back."
permalink: /json-ld/
nav_order: 8
grapharch:
  subject: urn:graphfmt:website:page:json-ld
---

# JSON-LD

You have this in `shop.jsonld`:

```json
{
  "@graph": [
    {"name": "Teapot", "@type": "Product", "@id": "shop:teapot", "price": 40.50,
     "tags": ["kitchen", "tea"], "label": {"@language": "nl", "@value": "Theepot"}},
    {"name": "Cup", "@type": "Product", "@id": "shop:cup", "price": 6}
  ],
  "@context": {
    "name": "schema:name",
    "tags": {"@container": "@list", "@id": "schema:keywords"},
    "@vocab": "http://example.com/shop#",
    "shop": "http://example.com/shop#",
    "schema": "http://schema.org/"
  }
}
```

`graphfmt shop.jsonld` makes this of it:

```json
{
  "@context": {
    "@vocab": "http://example.com/shop#",
    "name": "schema:name",
    "schema": "http://schema.org/",
    "shop": "http://example.com/shop#",
    "tags": { "@id": "schema:keywords", "@container": "@list" }
  },
  "@graph": [
    {
      "@id": "shop:cup",
      "@type": "Product",
      "name": "Cup",
      "price": 6
    },
    {
      "@id": "shop:teapot",
      "@type": "Product",
      "label": { "@value": "Theepot", "@language": "nl" },
      "name": "Teapot",
      "price": 40.50,
      "tags": ["kitchen", "tea"]
    }
  ]
}
```

[JSON-LD](https://www.w3.org/TR/json-ld11/) is a graph written as JSON. Its context says what
the names mean.

You can also [convert it](#convert-json-ld) to Turtle and the other formats, and [make
JSON-LD](#make-json-ld) from them.

## What stays

graphfmt keeps **the shape that you gave the document**, because programs may read the file as
plain JSON:

- the context, whether it is in the file or only an address. graphfmt never fetches it;
- all names and values as you wrote them: `40.50` stays `40.50`, and `"Caf\u00e9"` does not
  become `"Café"`;
- how things are nested, and whether one value is in an array or not;
- the order of every array but one.

So the same graph can still have several files, unlike with
[Turtle and RDF/XML](canonical-layout.md).

## Characters that nobody sees

A [character that nobody sees](canonical-layout.md#invisible-characters), such as
a zero-width space, becomes a code such as `\u200B`. The value stays the same, but now you can see
it in the file and in a diff. That goes for names and for the context too: JSON-LD can have a
prefix for a namespace with such a character, which Turtle cannot, because its prefixed names have
no codes.

## What is sorted

- **The members of every object**, because their order never means anything: `@context` first,
  then `@id` or `id`, `@type` or `type`, all others by their name, and `@included` and `@graph`
  last. `@value` comes where `@id` would. A value of the type `@json` is sorted too: a processor
  of JSON-LD 1.1 sorts its names anyway.
- **In a context**, keywords such as `@vocab` first, and then the terms.
- **The `@graph` of the document itself**, by `@id` as it is written. That array is a set, so its
  order does not mean anything. What has no `@id`, or only a label such as `_:b1`, comes last, in
  your order.

If the context in the file has other names for `@id` and `@graph`, such as `"uri": "@id"`,
graphfmt uses those too. A context that is only an address could change the names before it, so
those then do not count, unless your project has [a copy of it](#contexts-with-an-address).

## Contexts with an address

A context is often only an address:

```json
{ "@context": "https://example.com/shop/v1", "graph": [{ "id": "shop:teapot" }, { "id": "shop:cup" }] }
```

graphfmt never fetches it. The file is formatted anyway, but graphfmt cannot know that `graph`
stands for `@graph` here, so the nodes stay in your order. If you want them sorted, save the
context as a file in your repository, and name it in a [`.namespaces`](namespaces.md) file:

```text
@context https://example.com/shop/v1 contexts/shop-v1.jsonld
```

The path is relative to the folder of the `.namespaces` file. If more of these files have a line
for the same address, the nearest one counts. A copy can name other contexts, which need a
line of their own. If graphfmt needs a copy that is not there, or is not a context, it stops:

```text
shop.jsonld:1:15: error: cannot use the context <https://example.com/shop/v1>: /home/ada/shop/contexts/shop-v1.jsonld has no @context at its top
```

The document itself does not change: it keeps the address.

## The lines

- Every member and every item has its own line, two spaces further in.
- An array of plain values stays on one line if it fits in 120 characters. So does an object that
  has only keywords, such as `{ "@id": "shop:cup" }`.

## What is refused

The file then stays as it was.

- **The same name twice in one object.** JSON does not say which of the two counts.
- **Comments.** JSON has none.
- **[`--base`](usage.md#relative-iris).** Relative IRIs stay as they are.

The options for comments and prefixes have nothing to do here.

## Files that end in .json

Most `.json` files are not JSON-LD, such as `package.json`, and people care about their order. So
`graphfmt *.json` only formats a file that has a keyword of JSON-LD, such as `@context`, `@id`,
`@type` or `@graph`, as the name of a member at its top: in the object that is the document, or in
one of the objects in the array that is the document. It refuses all others and leaves them as
they are.

Some JSON-LD has no keyword there, such as an answer of a server that gives the context in an HTTP
header. Then say that it is JSON-LD:

```sh
graphfmt --syntax json-ld answer.json
```

For `.jsonld` files graphfmt does not ask. [Editors](editors.md) and [`graphfmt
namespaces`](namespaces.md) leave `.json` files alone.

## Nothing is lost

Before graphfmt writes a file, it reads the new text again and compares it with yours. Only the
two orders above, and the codes for characters that nobody sees, may differ. If anything else does,
it stops, and the file stays as it was.

## Convert JSON-LD

```sh
graphfmt shop.jsonld --output shop.ttl
```

`shop.ttl` then has the graph of [the example above](#json-ld):

```turtle
PREFIX shop: <http://example.com/shop#>
PREFIX schema: <http://schema.org/>

shop:cup a shop:Product ;
    shop:price 6 ;
    schema:name "Cup" ;
.

shop:teapot a shop:Product ;
    shop:label "Theepot"@nl ;
    shop:price 4.05E1 ;
    schema:keywords ( "kitchen" "tea" ) ;
    schema:name "Teapot" ;
.
```

The new file can be Turtle, TriG, N-Triples, N-Quads or RDF/XML, and `shop.jsonld` stays as it
is. All that is on the page [Convert a file](convert.md) goes for JSON-LD too.

- **Named graphs** need TriG or N-Quads.
- **Numbers** are what JSON-LD says that they are. A number with a point or an exponent is a
  floating-point number: `40.50` becomes `4.05E1`. If you want a decimal number, say so in the
  context, `"price": {"@type": "xsd:decimal"}`, and write the value as a string, `"40.50"`. Whole
  numbers keep all their digits.
- **`@direction`** becomes the base direction of RDF 1.2. Many programs do not know that yet.
- **`@index`** has no place in a graph. JSON-LD says so, and graphfmt tells you in a note how
  many indexes it left out.
- **Relative IRIs** need the address of the document. If it has no `@base`, give the address with
  [`--base`](usage.md#relative-iris).

### Contexts that are not in the file

To convert a file, graphfmt has to know every context. For one that is only an address, it needs
[your copy](#contexts-with-an-address). If there is none, the error has the line for your
`.namespaces` file:

```text
shop.jsonld:2:15: error: cannot use the context <https://example.com/shop/v1>: graphfmt does not fetch it; save it as a file, and name that in a .namespaces file, as in: @context https://example.com/shop/v1 contexts/v1.jsonld
```

### What is not converted

JSON-LD programs silently leave out what they cannot use. graphfmt stops instead, tells you the
line, and writes no file:

- **A name that the context does not know**, often a typing error:

  ```text
  shop.jsonld:9:7: error: the context gives no meaning to "pirce", so this would be lost; give each name an IRI in the context, or null if it is no data
  ```

- **Triple terms**, `@triple`. JSON-LD 1.1 has none.
- **A graph without statements**, `"@graph": []` beside an `@id`.
- **A blank node as a property**, such as `"_:size": 3`. RDF does not allow it.
- **IRIs and language tags that are not valid**, and the same name twice in one object.
- **One node longer than 16 MiB**, with all that is nested in it. The file itself can have any
  length.
- **A term of a context that is defined through more than 256 others**, each with the next.

## Make JSON-LD

```sh
graphfmt shop.ttl --output shop.jsonld
```

The Turtle file above becomes this:

```json
{
  "@context": {
    "schema": "http://schema.org/",
    "shop": "http://example.com/shop#",
    "xsd": "http://www.w3.org/2001/XMLSchema#"
  },
  "@graph": [
    {
      "@id": "shop:cup",
      "@type": "shop:Product",
      "schema:name": "Cup",
      "shop:price": 6
    },
    {
      "@id": "shop:teapot",
      "@type": "shop:Product",
      "schema:keywords": {
        "@list": ["kitchen", "tea"]
      },
      "schema:name": "Teapot",
      "shop:label": { "@value": "Theepot", "@language": "nl" },
      "shop:price": { "@value": "4.05E1", "@type": "xsd:double" }
    }
  ]
}
```

It has the same graph as your first file, but not its short names: Turtle does not know them. If a
program needs a context of its own, keep the JSON-LD file as the source, and convert from there.

- **The context** has only the prefixes that the file uses. JSON-LD has no empty prefix, so `:cup`
  becomes `ns:cup`. If your graph has an IRI such as `geo:52.1,4.9`, a prefix `geo` would change
  it, so that prefix becomes `geo1`.
- **Numbers and Booleans** are written as such if they mean exactly the same in JSON-LD, as `6` and
  `true` do. All others have their text and their type, so that `40.50` stays `40.50`.
- **Named graphs** stand in the `@graph` of the document, each with an `@id` and a `@graph` of its
  own.
- **Blank nodes** are nested where they are used. One that is used twice, or by itself, has a label
  such as `_:cac3f9a4563f626cd`, made from what the node says.

### What JSON-LD cannot have

- **Comments.** JSON has none. [Remarks about a subject](comments.md) become notes in the graph, as
  always. The other comments are left out, and graphfmt tells you how many, and where the first one
  is:

  ```text
  shop.ttl:4: warning: 3 comments are left out, because JSON-LD has no comments
  ```

  They are still in `shop.ttl`. If you name that file for the output too, graphfmt stops instead.
- **Triple terms.** JSON-LD 1.1 has none, so a file with one is an error, and no file is written.
- **A graph without statements.** That is an error too, as it is for N-Quads.

## What does not work

- **`graphfmt namespaces`** does not read `.jsonld` files.
