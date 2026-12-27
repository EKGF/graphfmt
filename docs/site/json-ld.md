---
title: "JSON-LD"
description: "How graphfmt formats JSON-LD files: your context, names and values stay, in one order and one layout."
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
those then do not count.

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
two orders above may differ. If anything else does, it stops, and the file stays as it was.

## What does not work

- **Converting** from or to JSON-LD. We [plan that](planned.md).
- **`graphfmt namespaces`** does not read `.jsonld` files.
